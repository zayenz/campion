//! Bottleneck assignment, k-best assignments and the assignment workspaces, the
//! `campion::graph` part of the bridge for the assignment extensions.
//!
//! The free functions return opaque results that own their arrays. The workspaces wrap
//! Rust's, so repeated solves, re-solves and forced-pair costs keep their buffers, and
//! they copy each result into the arrays C++ reads. A pair that no complete assignment
//! uses has an infinite forced cost in Rust, and C++ reads a flag per pair instead of
//! that number. Node and edge ids cross as `uint32_t` values. Every result is the one
//! Rust computes, so it matches Rust's exactly.

use campion_core::Cost;
use campion_graph::assignment::{
    self, AssignmentOutcome, AssignmentStatus, AssignmentWorkspace, BottleneckAssignment, CostedAssignment,
    DenseAssignmentWorkspace, DenseInstance, Instance, UnknownNode,
};
use campion_graph::{Graph, NodeId, Sides};

use super::ffi::{AssignmentError, AssignmentStatus as Status};
use super::{copy_nodes, edge_ids, node_ids};

impl From<AssignmentStatus> for Status {
    fn from(status: AssignmentStatus) -> Self {
        match status {
            AssignmentStatus::Optimal => Self::Optimal,
            AssignmentStatus::Infeasible => Self::Infeasible,
        }
    }
}

impl From<UnknownNode> for AssignmentError {
    fn from(_: UnknownNode) -> Self {
        Self::UnknownNode
    }
}

/// The result of a bottleneck assignment, with ids as C++ reads them.
struct Bottleneck<C> {
    status: Status,
    edges: Vec<u32>,
    bottleneck: C,
    violator: Vec<u32>,
}

impl<C: Cost + Copy> From<AssignmentOutcome<BottleneckAssignment<C>>> for Bottleneck<C> {
    fn from(outcome: AssignmentOutcome<BottleneckAssignment<C>>) -> Self {
        match outcome {
            AssignmentOutcome::Optimal(found) => Self {
                status: Status::Optimal,
                edges: edge_ids(&found.edges),
                bottleneck: found.bottleneck,
                violator: node_ids(&found.violator),
            },
            AssignmentOutcome::Infeasible { violator } => Self {
                status: Status::Infeasible,
                edges: Vec::new(),
                bottleneck: C::ZERO,
                violator: node_ids(&violator),
            },
        }
    }
}

fn bottleneck_assignment<C: Cost + Copy>(
    graph: &Graph,
    is_right: &[bool],
    costs: &[C],
) -> Result<Bottleneck<C>, AssignmentError> {
    let sides = Sides::new(graph, is_right.to_vec()).map_err(assignment::AssignmentError::Sides)?;
    Ok(assignment::bottleneck_assignment(graph, &sides, costs)?.into())
}

/// The assignments of a k-best search, flattened into arrays. Assignment `i` costs
/// `costs[i]` and has the edges `edges[offsets[i]..offsets[i + 1]]`.
struct FlatAssignments<C> {
    status: Status,
    costs: Vec<C>,
    edges: Vec<u32>,
    offsets: Vec<usize>,
    violator: Vec<u32>,
}

impl<C: Cost + Copy> From<AssignmentOutcome<Vec<CostedAssignment<C>>>> for FlatAssignments<C> {
    fn from(outcome: AssignmentOutcome<Vec<CostedAssignment<C>>>) -> Self {
        let mut flat = Self {
            status: Status::Optimal,
            costs: Vec::new(),
            edges: Vec::new(),
            offsets: vec![0],
            violator: Vec::new(),
        };
        match outcome {
            AssignmentOutcome::Optimal(found) => {
                for assignment in found {
                    flat.costs.push(assignment.cost);
                    flat.edges
                        .extend(assignment.edges.iter().map(|edge| edge.index() as u32));
                    flat.offsets.push(flat.edges.len());
                }
            }
            AssignmentOutcome::Infeasible { violator } => {
                flat.status = Status::Infeasible;
                flat.violator = node_ids(&violator);
            }
        }
        flat
    }
}

fn k_best_assignments<C: Cost + Copy>(
    graph: &Graph,
    is_right: &[bool],
    costs: &[C],
    k: usize,
) -> Result<FlatAssignments<C>, AssignmentError> {
    let sides = Sides::new(graph, is_right.to_vec()).map_err(assignment::AssignmentError::Sides)?;
    Ok(assignment::k_best_assignments(graph, &sides, costs, k)?.into())
}

/// Copies, per pair, whether its forced cost is finite, which is whether some complete
/// assignment uses it, into `buffer`.
fn copy_completable<C: Cost + Copy>(buffer: &mut Vec<bool>, forced_costs: &[C]) {
    buffer.clear();
    buffer.extend(forced_costs.iter().map(|cost| !cost.is_infinite()));
}

/// Copies the node ids of `changed` into `buffer`.
fn copy_changed(buffer: &mut Vec<NodeId>, changed: &[u32]) {
    buffer.clear();
    buffer.extend(changed.iter().map(|&node| NodeId::new(node)));
}

/// Empties `buffer` and keeps room in it for `count` nodes.
fn reserve_nodes(buffer: &mut Vec<NodeId>, count: usize) {
    buffer.clear();
    buffer.reserve(count);
}

/// Checks `is_right` against `graph` into `kept`, reusing its buffer, and returns it.
fn check_sides<'a>(
    kept: &'a mut Option<Sides>,
    graph: &Graph,
    is_right: &[bool],
) -> Result<&'a Sides, AssignmentError> {
    match kept.as_mut() {
        Some(sides) => sides
            .replace(graph, is_right)
            .map_err(assignment::AssignmentError::Sides)?,
        None => *kept = Some(Sides::new(graph, is_right.to_vec()).map_err(assignment::AssignmentError::Sides)?),
    }
    Ok(kept.as_ref().expect("a split was just checked"))
}

/// A sparse assignment workspace and its last result, copied into the arrays C++ reads.
struct SparseWorkspace<C> {
    solver: AssignmentWorkspace<C>,
    /// The last split checked, kept for its buffer, even after a refusal.
    sides: Option<Sides>,
    /// The nodes that `reoptimise` names, with room for each node of the last graph.
    changed: Vec<NodeId>,
    edges: Vec<u32>,
    violator: Vec<u32>,
    completable: Vec<bool>,
}

impl<C: Cost + Copy> SparseWorkspace<C> {
    fn new() -> Self {
        Self {
            solver: AssignmentWorkspace::new(),
            sides: None,
            changed: Vec::new(),
            edges: Vec::new(),
            violator: Vec::new(),
            completable: Vec::new(),
        }
    }

    fn solve(&mut self, graph: &Graph, is_right: &[bool], costs: &[C]) -> Result<AssignmentStatus, AssignmentError> {
        let sides = check_sides(&mut self.sides, graph, is_right)?;
        let status = self.solver.solve(&Instance::new(graph, sides, costs)?);
        self.copy_result(graph);
        Ok(status)
    }

    fn reoptimise(
        &mut self,
        graph: &Graph,
        is_right: &[bool],
        costs: &[C],
        changed: &[u32],
    ) -> Result<AssignmentStatus, AssignmentError> {
        let sides = check_sides(&mut self.sides, graph, is_right)?;
        let instance = Instance::new(graph, sides, costs)?;
        copy_changed(&mut self.changed, changed);
        let status = self.solver.reoptimise(&instance, &self.changed)?;
        self.copy_result(graph);
        Ok(status)
    }

    fn compute_forced_costs(&mut self, graph: &Graph, is_right: &[bool], costs: &[C]) -> Result<(), AssignmentError> {
        let sides = check_sides(&mut self.sides, graph, is_right)?;
        self.solver.compute_forced_costs(&Instance::new(graph, sides, costs)?);
        // With other sides this solved from scratch first, so the result may be new.
        self.copy_result(graph);
        copy_completable(&mut self.completable, self.solver.forced_costs());
        Ok(())
    }

    /// Copies the solver's last result in and empties the flags, as a solve empties the
    /// forced costs. An assignment has at most one edge per two nodes, and a violator as
    /// many nodes, so keeping room for that many, and for each node in `changed`, lets a
    /// later call for a graph of no more nodes allocate nothing.
    fn copy_result(&mut self, graph: &Graph) {
        reserve_nodes(&mut self.changed, graph.node_count() as usize);
        let capacity = graph.node_count() as usize / 2;
        self.edges.clear();
        self.edges.reserve(capacity);
        self.edges
            .extend(self.solver.edges().iter().map(|edge| edge.index() as u32));
        copy_nodes(&mut self.violator, self.solver.violator(), capacity);
        self.completable.clear();
    }
}

/// A dense assignment workspace and its last result, copied into the arrays C++ reads.
struct DenseWorkspace<C> {
    solver: DenseAssignmentWorkspace<C>,
    /// The rows and columns that `reoptimise` names, with room for every row and column
    /// of the last matrix.
    changed: Vec<NodeId>,
    /// Per row, its column, or -1 if it is free.
    columns: Vec<i64>,
    violator: Vec<u32>,
    completable: Vec<bool>,
}

impl<C: Cost + Copy> DenseWorkspace<C> {
    fn new() -> Self {
        Self {
            solver: DenseAssignmentWorkspace::new(),
            changed: Vec::new(),
            columns: Vec::new(),
            violator: Vec::new(),
            completable: Vec::new(),
        }
    }

    fn solve(&mut self, rows: u32, columns: u32, costs: &[C]) -> Result<AssignmentStatus, AssignmentError> {
        let status = self.solver.solve(&DenseInstance::new(rows, columns, costs)?);
        self.copy_result(rows, columns);
        Ok(status)
    }

    fn reoptimise(
        &mut self,
        rows: u32,
        columns: u32,
        costs: &[C],
        changed: &[u32],
    ) -> Result<AssignmentStatus, AssignmentError> {
        let instance = DenseInstance::new(rows, columns, costs)?;
        copy_changed(&mut self.changed, changed);
        let status = self.solver.reoptimise(&instance, &self.changed)?;
        self.copy_result(rows, columns);
        Ok(status)
    }

    fn compute_forced_costs(&mut self, rows: u32, columns: u32, costs: &[C]) -> Result<(), AssignmentError> {
        self.solver
            .compute_forced_costs(&DenseInstance::new(rows, columns, costs)?);
        // With another shape this solved from scratch first, so the result may be new.
        self.copy_result(rows, columns);
        copy_completable(&mut self.completable, self.solver.forced_costs());
        Ok(())
    }

    /// Copies the solver's last result in and empties the flags, as a solve empties the
    /// forced costs. It keeps room for a violator of the smaller side, and for each row
    /// and column in `changed`, so that a later call for a matrix of no more rows and
    /// columns allocates nothing.
    fn copy_result(&mut self, rows: u32, columns: u32) {
        reserve_nodes(&mut self.changed, rows as usize + columns as usize);
        self.columns.clear();
        self.columns
            .extend(self.solver.columns().iter().map(|column| column.map_or(-1, i64::from)));
        copy_nodes(&mut self.violator, self.solver.violator(), rows.min(columns) as usize);
        self.completable.clear();
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use super::{Bottleneck, DenseWorkspace, FlatAssignments, SparseWorkspace};
    use crate::graph::ffi::{AssignmentError, AssignmentStatus, Graph};
    use crate::guarded;

    #[diplomat::macro_rules]
    macro_rules! bind_assignment_extensions {
        (
            $cost:ty,
            $bottleneck:ident,
            $bottleneck_solve:ident,
            $k_best:ident,
            $k_best_solve:ident,
            $workspace:ident,
            $dense_workspace:ident
        ) => {
            /// The outcome of a bottleneck assignment. After an infeasible solve,
            /// `edges` is empty and `bottleneck` is zero.
            ///
            /// Only comparisons touch the costs, so the result is exact on `double` too.
            #[diplomat::opaque]
            pub struct $bottleneck(Bottleneck<$cost>);

            impl $bottleneck {
                pub fn status(&self) -> AssignmentStatus {
                    self.0.status
                }

                /// The chosen edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.edges
                }

                /// The largest cost of `edges`, or zero if the smaller side is empty.
                pub fn bottleneck(&self) -> $cost {
                    self.0.bottleneck
                }

                /// Nodes of the smaller side, in ascending id order, with fewer
                /// neighbours than members. After an optimal solve that counts only the
                /// pairs that cost less than `bottleneck`, which proves that no
                /// assignment has a smaller largest cost, and after an infeasible one it
                /// counts every finite pair.
                pub fn violator<'a>(&'a self) -> &'a [u32] {
                    &self.0.violator
                }
            }

            /// Finds an assignment of the bipartite `graph` whose largest pair cost is
            /// least, which covers every node of its smaller side, the left one on a
            /// tie. `is_right` has one flag per node, true for the right side, and
            /// `costs` has one cost per edge, indexed by edge id. An infinite cost
            /// forbids its edge.
            #[diplomat::attr(cpp, rename = "bottleneck_assignment")]
            pub fn $bottleneck_solve(
                graph: &Graph,
                is_right: &[bool],
                costs: &[$cost],
            ) -> Result<Box<$bottleneck>, AssignmentError> {
                guarded(AssignmentError::Panic, || {
                    let found = super::bottleneck_assignment(&graph.0, is_right, costs)?;
                    Ok(Box::new($bottleneck(found)))
                })
            }

            /// The cheapest assignments of a k-best search, in non-decreasing order of
            /// cost. Assignment `i` costs `costs()[i]` and has the edges
            /// `edges()[offsets()[i]]` up to, but not including,
            /// `edges()[offsets()[i + 1]]`, in ascending id order. After an infeasible
            /// search, only `violator` has meaning.
            ///
            /// On `double` the costs can round, so the list can be out of order or miss
            /// an assignment.
            #[diplomat::opaque]
            pub struct $k_best(FlatAssignments<$cost>);

            impl $k_best {
                pub fn status(&self) -> AssignmentStatus {
                    self.0.status
                }

                /// Per assignment, the total cost of its edges, summed in ascending id
                /// order.
                pub fn costs<'a>(&'a self) -> &'a [$cost] {
                    &self.0.costs
                }

                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.edges
                }

                /// One offset per assignment and one more, starting with 0.
                pub fn offsets<'a>(&'a self) -> &'a [usize] {
                    &self.0.offsets
                }

                /// Nodes of the smaller side, in ascending id order, with fewer
                /// neighbours than members.
                pub fn violator<'a>(&'a self) -> &'a [u32] {
                    &self.0.violator
                }
            }

            /// Finds the `k` cheapest distinct assignments of the bipartite `graph` by
            /// Murty's method, or all of them if there are fewer, with `is_right` and
            /// `costs` as `minimum_assignment` takes them. Two assignments are distinct
            /// when their sets of edges differ, so parallel edges give distinct
            /// assignments. If none exists, whatever `k` is, the outcome is infeasible.
            #[diplomat::attr(cpp, rename = "k_best_assignments")]
            pub fn $k_best_solve(
                graph: &Graph,
                is_right: &[bool],
                costs: &[$cost],
                k: usize,
            ) -> Result<Box<$k_best>, AssignmentError> {
                guarded(AssignmentError::Panic, || {
                    let found = super::k_best_assignments(&graph.0, is_right, costs, k)?;
                    Ok(Box::new($k_best(found)))
                })
            }

            /// The buffers of a minimum assignment of a bipartite `Graph` and its last
            /// result, reused between calls, and the state that `reoptimise` starts
            /// from. Once a solve has warmed it up, and a first `compute_forced_costs`
            /// the buffers of its own, it allocates nothing for a graph whose sides are
            /// no larger than those of one it has solved, when each re-solve names each
            /// node at most once.
            ///
            /// Each call takes `is_right` and `costs` as `minimum_assignment` does.
            /// After an optimal result `violator` is empty, and after an infeasible one
            /// only `violator` has meaning. Before the first solve every result is empty
            /// or zero. A refusal keeps the previous result, except after `Panic`.
            #[diplomat::opaque_mut]
            pub struct $workspace(SparseWorkspace<$cost>);

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace(SparseWorkspace::new()))
                }

                /// Solves from scratch, as `minimum_assignment` does, and replaces the
                /// previous result.
                pub fn solve(
                    &mut self,
                    graph: &Graph,
                    is_right: &[bool],
                    costs: &[$cost],
                ) -> Result<AssignmentStatus, AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0.solve(&graph.0, is_right, costs).map(Into::into)
                    })
                }

                /// Solves again from the last result after some costs changed, with
                /// `changed` naming every node with a cost that fell or became finite.
                /// A rise needs no declaration, and neither does an edge forbidden with
                /// an infinite cost. Either end of an edge may be named. With other
                /// sides, this solves from scratch. If an undeclared cost fell, the
                /// result can be suboptimal.
                pub fn reoptimise(
                    &mut self,
                    graph: &Graph,
                    is_right: &[bool],
                    costs: &[$cost],
                    changed: &[u32],
                ) -> Result<AssignmentStatus, AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0
                            .reoptimise(&graph.0, is_right, costs, changed)
                            .map(Into::into)
                    })
                }

                /// Computes, per edge, the least cost of a complete assignment that
                /// uses it, which `forced_costs` and `completable` then return. The
                /// instance must be that of the last solve or re-solve. With other
                /// sides, this solves it from scratch first.
                pub fn compute_forced_costs(
                    &mut self,
                    graph: &Graph,
                    is_right: &[bool],
                    costs: &[$cost],
                ) -> Result<(), AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0.compute_forced_costs(&graph.0, is_right, costs)
                    })
                }

                /// Per edge, its forced cost, where `completable` is true. Elsewhere no
                /// complete assignment uses the edge, and the entry holds the cost
                /// type's infinity, `INT64_MAX` or positive infinity. Empty
                /// until `compute_forced_costs` runs after the last solve or re-solve.
                pub fn forced_costs<'a>(&'a self) -> &'a [$cost] {
                    self.0.solver.forced_costs()
                }

                /// Per edge, whether some complete assignment uses it, which is false
                /// for a self-loop, an infinite edge and every edge after an infeasible
                /// result. Empty when `forced_costs` is.
                pub fn completable<'a>(&'a self) -> &'a [bool] {
                    &self.0.completable
                }

                /// The chosen edges, in ascending id order.
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.0.edges
                }

                /// Per node, its potential, which proves the assignment of least cost,
                /// on `double` only as `minimum_assignment` says.
                pub fn potentials<'a>(&'a self) -> &'a [$cost] {
                    self.0.solver.potentials()
                }

                /// The total cost of `edges`, summed in ascending id order.
                pub fn cost(&self) -> $cost {
                    self.0.solver.cost()
                }

                /// How many nodes the searches of the last solve or re-solve scanned.
                pub fn scans(&self) -> u64 {
                    self.0.solver.scans()
                }

                /// How many searches the last solve or re-solve ran. A re-solve runs
                /// one per pair that it freed.
                pub fn searches(&self) -> u64 {
                    self.0.solver.searches()
                }

                /// Nodes of the smaller side, in ascending id order, with fewer
                /// neighbours than members.
                pub fn violator<'a>(&'a self) -> &'a [u32] {
                    &self.0.violator
                }
            }

            /// The buffers of a minimum assignment of a cost matrix and its last result,
            /// reused between calls, and the state that `reoptimise` starts from. Once
            /// a solve has warmed it up, and a first `compute_forced_costs` the buffers
            /// of its own, it allocates nothing for a matrix with no more rows and no
            /// more columns than one it has solved, when each re-solve names each row
            /// and column at most once.
            ///
            /// Each call takes `rows * columns` costs in row-major order. Matrix row `r`
            /// is node `r` and matrix column `c` is node `rows + c`, which `changed`
            /// and `violator` use. An infinite cost forbids its pair. After an optimal
            /// result `violator` is empty, and after an infeasible one only `violator`
            /// has meaning. Before the first solve every result is empty or zero. A
            /// refusal keeps the previous result, except after `Panic`.
            #[diplomat::opaque_mut]
            pub struct $dense_workspace(DenseWorkspace<$cost>);

            impl $dense_workspace {
                pub fn create() -> Box<$dense_workspace> {
                    Box::new($dense_workspace(DenseWorkspace::new()))
                }

                /// Finds an assignment of least cost that covers every row or every
                /// column, whichever are fewer, and replaces the previous result.
                pub fn solve(
                    &mut self,
                    rows: u32,
                    columns: u32,
                    costs: &[$cost],
                ) -> Result<AssignmentStatus, AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0.solve(rows, columns, costs).map(Into::into)
                    })
                }

                /// Solves again from the last result after some costs changed, with
                /// `changed` naming every row and column with a cost that fell or
                /// became finite. A rise needs no declaration, and neither does a pair
                /// forbidden with an infinite cost. With another shape, this solves
                /// from scratch. If an undeclared cost fell, the result can be
                /// suboptimal.
                pub fn reoptimise(
                    &mut self,
                    rows: u32,
                    columns: u32,
                    costs: &[$cost],
                    changed: &[u32],
                ) -> Result<AssignmentStatus, AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0.reoptimise(rows, columns, costs, changed).map(Into::into)
                    })
                }

                /// Computes, per pair, the least cost of a complete assignment that
                /// uses it, which `forced_costs` and `completable` then return. The
                /// instance must be that of the last solve or re-solve. With another
                /// shape, this solves it from scratch first.
                pub fn compute_forced_costs(
                    &mut self,
                    rows: u32,
                    columns: u32,
                    costs: &[$cost],
                ) -> Result<(), AssignmentError> {
                    guarded(AssignmentError::Panic, || {
                        self.0.compute_forced_costs(rows, columns, costs)
                    })
                }

                /// Per pair in row-major order, its forced cost, where `completable` is
                /// true. Elsewhere no complete assignment uses the pair, and the entry
                /// holds the cost type's infinity, `INT64_MAX` or positive infinity.
                /// Empty until `compute_forced_costs` runs after the last
                /// solve or re-solve.
                pub fn forced_costs<'a>(&'a self) -> &'a [$cost] {
                    self.0.solver.forced_costs()
                }

                /// Per pair in row-major order, whether some complete assignment uses
                /// it, which is false for a forbidden pair and every pair after an
                /// infeasible result. Empty when `forced_costs` is.
                pub fn completable<'a>(&'a self) -> &'a [bool] {
                    &self.0.completable
                }

                /// Per row, its column, or -1 if it is free, which happens only when
                /// there are more rows than columns.
                pub fn columns<'a>(&'a self) -> &'a [i64] {
                    &self.0.columns
                }

                /// Per row, its potential. With `column_potentials`, this proves the
                /// assignment of least cost, on `double` only as `minimum_assignment`
                /// says.
                pub fn row_potentials<'a>(&'a self) -> &'a [$cost] {
                    self.0.solver.row_potentials()
                }

                /// Per column, its potential.
                pub fn column_potentials<'a>(&'a self) -> &'a [$cost] {
                    self.0.solver.column_potentials()
                }

                /// The total cost, summed in ascending row order.
                pub fn cost(&self) -> $cost {
                    self.0.solver.cost()
                }

                /// How many rows or columns the searches of the last solve or re-solve
                /// scanned.
                pub fn scans(&self) -> u64 {
                    self.0.solver.scans()
                }

                /// How many searches the last solve or re-solve ran. A re-solve runs
                /// one per pair that it freed.
                pub fn searches(&self) -> u64 {
                    self.0.solver.searches()
                }

                /// Rows or columns of the smaller side, as node ids in ascending order,
                /// with fewer neighbours than members.
                pub fn violator<'a>(&'a self) -> &'a [u32] {
                    &self.0.violator
                }
            }
        };
    }

    bind_assignment_extensions!(
        i64,
        Int64BottleneckAssignment,
        bottleneck_assignment_int64,
        Int64KBestAssignments,
        k_best_assignments_int64,
        Int64AssignmentWorkspace,
        Int64DenseAssignmentWorkspace
    );
    bind_assignment_extensions!(
        f64,
        Float64BottleneckAssignment,
        bottleneck_assignment_float64,
        Float64KBestAssignments,
        k_best_assignments_float64,
        Float64AssignmentWorkspace,
        Float64DenseAssignmentWorkspace
    );
}
