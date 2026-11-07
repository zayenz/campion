//! The `campion::graph` part of the bridge.
//!
//! Node, edge and arc ids cross as plain `uint32_t` values. Each cost type has its
//! own result types, and each solve is overloaded on the cost span.
//!
//! Every result is the one Rust computes, by the same arithmetic in the same order,
//! so it matches Rust's exactly for both cost types. On `i64` it is exact. On `f64`
//! it rounds as Rust's does: a forest total is exact when the forest's weights are
//! integers whose magnitudes sum to less than 2^53, and the flow and cut pages say
//! when their values are exact and their cuts minimum.

use campion_graph::{EdgeId, cut, cut_tree, flow, spanning};

impl From<campion_graph::GraphError> for ffi::GraphError {
    fn from(error: campion_graph::GraphError) -> Self {
        use campion_graph::GraphError as Refusal;

        match error {
            Refusal::UnknownNode { .. } => Self::UnknownNode,
            Refusal::EndpointCounts { .. } => Self::EndpointCounts,
            Refusal::TooManyEdges => Self::TooManyEdges,
            Refusal::TooManyNodes => unreachable!("a uint32_t node count always fits"),
        }
    }
}

/// Returns edge ids as the `uint32_t` values C++ reads.
fn edge_ids(edges: &[EdgeId]) -> Vec<u32> {
    edges.iter().map(|edge| edge.index() as u32).collect()
}

impl From<spanning::ForestError> for ffi::ForestError {
    fn from(error: spanning::ForestError) -> Self {
        use spanning::ForestError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<flow::FlowError> for ffi::FlowError {
    fn from(error: flow::FlowError) -> Self {
        use flow::FlowError as Refusal;

        match error {
            Refusal::CapacityCount { .. } => Self::CapacityCount,
            Refusal::InvalidCapacity { .. } => Self::InvalidCapacity,
            Refusal::UnknownNode { .. } => Self::UnknownNode,
            Refusal::SameTerminals { .. } => Self::SameTerminals,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<cut::CutError> for ffi::CutError {
    fn from(error: cut::CutError) -> Self {
        use cut::CutError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::TooFewNodes { .. } => Self::TooFewNodes,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

impl From<cut_tree::CutTreeError> for ffi::CutTreeError {
    fn from(error: cut_tree::CutTreeError) -> Self {
        use cut_tree::CutTreeError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
        }
    }
}

/// Solves `instance` in `workspace`, and copies the path of an infeasible outcome
/// into `path`, whose buffer is reused.
fn solve_flow<C: campion_core::Cost>(
    workspace: &mut flow::FlowWorkspace<C>,
    path: &mut Vec<u32>,
    instance: &flow::Instance<'_, C>,
) -> ffi::FlowStatus {
    let status = workspace.maximum_flow(instance);
    path.clear();
    // A path visits each node at most once. Reserving for every node, as the
    // workspace does for its own path, keeps a later solve from allocating.
    path.reserve(workspace.closest_to_source().len());
    path.extend(workspace.infinite_path().iter().map(|arc| arc.index() as u32));
    match status {
        flow::FlowStatus::Optimal => ffi::FlowStatus::Optimal,
        flow::FlowStatus::Infeasible => ffi::FlowStatus::Infeasible,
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
    use campion_core::Cost;
    use campion_graph::cut::CutOutcome;
    use campion_graph::{NodeId, cut, cut_tree, flow, spanning};

    use super::{edge_ids, solve_flow};
    use crate::guarded;

    /// Why `Graph::create` or `Digraph::create` refused its input.
    pub enum GraphError {
        /// An end of an edge is not below the node count.
        UnknownNode,
        /// `sources` and `targets` have different lengths.
        EndpointCounts,
        /// There are more than 2^31 - 1 edges.
        TooManyEdges,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `minimum_spanning_forest` returned no forest.
    ///
    /// To forbid an edge, use `INF` as an `int64_t` weight and
    /// `std::numeric_limits<double>::infinity()` as a `double` weight. `INF` in a
    /// `double` span is an ordinary large number.
    #[diplomat::attr(
        cpp,
        custom_extra_code(
            source = "/// The `int64_t` weight that forbids an edge.\ninline constexpr int64_t INF = INT64_MAX;",
            location = "post_def_block"
        )
    )]
    pub enum ForestError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN or negative infinity.
        InvalidWeight,
        /// The forest's non-negative weights, or the magnitudes of its negative
        /// weights, sum to the magnitude of infinity or more. Each part is judged
        /// alone, so a forest is refused even when its total would fit.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `maximum_flow` refused its network. The workspace keeps its previous
    /// result, except after `Panic`.
    pub enum FlowError {
        /// The capacity span does not have one capacity per edge.
        CapacityCount,
        /// A capacity is NaN, negative infinity or negative, even on a self-loop.
        InvalidCapacity,
        /// A terminal is not below the node count.
        UnknownNode,
        /// The source and the sink are one node.
        SameTerminals,
        /// With T the total of the finite capacities of edges that are not
        /// self-loops, 4T is not finite. So the largest `int64_t` total accepted is
        /// 2^61 - 1, even when the flow would be smaller.
        Overflow,
        /// Campion panicked, which is a bug. The workspace's results have no
        /// meaning until its next solve.
        Panic,
    }

    /// How a solve of a flow workspace ended.
    pub enum FlowStatus {
        /// The workspace holds a maximum flow and its two closest minimum cuts,
        /// which on `double` round as the workspace says.
        Optimal,
        /// Every s-t cut crosses an infinite edge, and the workspace holds a path
        /// of infinite arcs.
        Infeasible,
    }

    /// Why `global_minimum_cut` returned no outcome.
    pub enum CutError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN, negative infinity or negative, even on a self-loop.
        InvalidWeight,
        /// The graph has fewer than two nodes, so it has no cut.
        TooFewNodes,
        /// With T the total of the finite weights of edges that are not
        /// self-loops, 2T is not finite. So the largest `int64_t` total accepted is
        /// 2^62 - 1, even when the cut would be smaller.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// How a global minimum cut ended.
    pub enum CutStatus {
        /// The outcome holds a global minimum cut, up to rounding on `double`.
        Optimal,
        /// Every cut crosses an infinite edge, and the outcome holds infinite edges
        /// that span the graph.
        Infeasible,
    }

    /// Why `minimum_cut_tree` returned no tree.
    pub enum CutTreeError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN, infinite or negative, even on a self-loop.
        InvalidWeight,
        /// With T the total of the weights of edges that are not self-loops, 4T is
        /// not finite. So the largest `int64_t` total accepted is 2^61 - 1.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// An undirected multigraph, which never changes once it is built.
    ///
    /// Edge `i` joins `sources[i]` and `targets[i]`, so edge ids follow input
    /// order. Parallel edges and self-loops are kept.
    #[diplomat::opaque]
    pub struct Graph(campion_graph::Graph);

    impl Graph {
        pub fn create(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Box<Graph>, GraphError> {
            guarded(GraphError::Panic, || {
                let graph = campion_graph::Graph::from_edges(node_count, sources, targets)?;
                Ok(Box::new(Graph(graph)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        pub fn edge_count(&self) -> u32 {
            self.0.edge_count()
        }
    }

    /// A directed multigraph, which never changes once it is built.
    ///
    /// Edge `i` runs from `sources[i]` to `targets[i]`, so edge ids follow input
    /// order. Parallel edges and self-loops are kept.
    #[diplomat::opaque]
    pub struct Digraph(campion_graph::Digraph);

    impl Digraph {
        pub fn create(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Box<Digraph>, GraphError> {
            guarded(GraphError::Panic, || {
                let graph = campion_graph::Digraph::from_edges(node_count, sources, targets)?;
                Ok(Box::new(Digraph(graph)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        pub fn edge_count(&self) -> u32 {
            self.0.edge_count()
        }
    }

    /// Per node, whether it is in the subtree below one edge of a cut tree.
    #[diplomat::opaque]
    pub struct Subtree(Vec<bool>);

    impl Subtree {
        pub fn flags<'a>(&'a self) -> &'a [bool] {
            &self.0
        }
    }

    #[diplomat::macro_rules]
    macro_rules! bind_forest {
        ($cost:ty, $forest:ident, $solve:ident) => {
            /// A minimum spanning forest: its edge ids in ascending order and
            /// their total weight.
            #[diplomat::opaque]
            pub struct $forest {
                edges: Vec<u32>,
                weight: $cost,
            }

            impl $forest {
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                pub fn weight(&self) -> $cost {
                    self.weight
                }
            }

            /// Finds the minimum spanning forest of `graph` with Kruskal's
            /// algorithm. `weights` has one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "minimum_spanning_forest")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$forest>, ForestError> {
                guarded(ForestError::Panic, || {
                    let forest = spanning::minimum_spanning_forest(&graph.0, weights)?;
                    Ok(Box::new($forest {
                        edges: edge_ids(&forest.edges),
                        weight: forest.weight,
                    }))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_flow {
        ($cost:ty, $workspace:ident) => {
            /// The buffers of Dinic's algorithm and its last result, reused between
            /// solves. Once warmed up, it allocates nothing for a network no larger
            /// than one it has solved.
            ///
            /// After an optimal solve, `infinite_path` is empty. After an infeasible
            /// one, only `infinite_path` has meaning. Before the first solve every
            /// result is empty or zero.
            ///
            /// On `double` the search rounds as Rust's does, so the flow may break
            /// a capacity or conservation by a little, and its value may differ
            /// from its cuts'. The cuts prove the flow maximum only when the
            /// capacities, the flows and their sums are integers below 2^53.
            #[diplomat::opaque_mut]
            pub struct $workspace {
                solver: flow::FlowWorkspace<$cost>,
                path: Vec<u32>,
            }

            impl $workspace {
                pub fn create() -> Box<$workspace> {
                    Box::new($workspace {
                        solver: flow::FlowWorkspace::new(),
                        path: Vec::new(),
                    })
                }

                /// Finds a maximum flow from `source` to `sink` with Dinic's
                /// algorithm, along each edge from its first end to its second.
                /// `capacities` has one capacity per edge, indexed by edge id.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_directed(
                    &mut self,
                    graph: &Digraph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let (source, sink) = (NodeId::new(source), NodeId::new(sink));
                        let instance = flow::Instance::directed(&graph.0, capacities, source, sink)?;
                        Ok(solve_flow(&mut self.solver, &mut self.path, &instance))
                    })
                }

                /// Finds a maximum flow as the directed overload does, but each
                /// edge carries flow either way.
                #[diplomat::attr(cpp, rename = "maximum_flow")]
                pub fn maximum_flow_undirected(
                    &mut self,
                    graph: &Graph,
                    capacities: &[$cost],
                    source: u32,
                    sink: u32,
                ) -> Result<FlowStatus, FlowError> {
                    guarded(FlowError::Panic, || {
                        let (source, sink) = (NodeId::new(source), NodeId::new(sink));
                        let instance = flow::Instance::undirected(&graph.0, capacities, source, sink)?;
                        Ok(solve_flow(&mut self.solver, &mut self.path, &instance))
                    })
                }

                /// Per edge, the net flow from its first end to its second, which
                /// on a `Graph` may be negative.
                pub fn flows<'a>(&'a self) -> &'a [$cost] {
                    self.solver.flows()
                }

                /// The net flow out of the source, summed in ascending edge id order.
                pub fn value(&self) -> $cost {
                    self.solver.value()
                }

                /// Per node, whether it is on the source side of the minimum cut
                /// closest to the source.
                pub fn closest_to_source<'a>(&'a self) -> &'a [bool] {
                    self.solver.closest_to_source()
                }

                /// Per node, whether it is on the source side of the minimum cut
                /// closest to the sink.
                pub fn closest_to_sink<'a>(&'a self) -> &'a [bool] {
                    self.solver.closest_to_sink()
                }

                /// Whether exactly one set of nodes gives a minimum cut.
                pub fn is_cut_unique(&self) -> bool {
                    self.solver.is_cut_unique()
                }

                /// The arc ids of a shortest path of infinite arcs from the source
                /// to the sink. Arc `2e` runs along edge `e` from its first end to
                /// its second, and arc `2e + 1` runs back.
                pub fn infinite_path<'a>(&'a self) -> &'a [u32] {
                    &self.path
                }

                /// How many blocking flows the last solve pushed.
                pub fn phases(&self) -> u32 {
                    self.solver.phases()
                }
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cut {
        ($cost:ty, $outcome:ident, $solve:ident) => {
            /// The outcome of a global minimum cut. After an optimal solve,
            /// `infinite_edges` is empty. After an infeasible one, `side` is empty
            /// and `value` is zero.
            ///
            /// On `double` the cut is minimum only up to rounding. It is a true
            /// minimum, and its value exact, when the weights are integers and T,
            /// as `CutError::Overflow` defines it, is below 2^53.
            #[diplomat::opaque]
            pub struct $outcome {
                status: CutStatus,
                side: Vec<bool>,
                value: $cost,
                infinite_edges: Vec<u32>,
            }

            impl $outcome {
                pub fn status(&self) -> CutStatus {
                    self.status
                }

                /// Per node, whether it is on the side of the cut that does not
                /// hold node 0.
                pub fn side<'a>(&'a self) -> &'a [bool] {
                    &self.side
                }

                /// The total weight of the edges that cross the cut, summed in
                /// ascending edge id order.
                pub fn value(&self) -> $cost {
                    self.value
                }

                /// Infinite edges, in ascending id order, that form a spanning tree.
                pub fn infinite_edges<'a>(&'a self) -> &'a [u32] {
                    &self.infinite_edges
                }
            }

            /// Finds a global minimum cut of `graph` with Stoer and Wagner's
            /// algorithm. `weights` has one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "global_minimum_cut")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$outcome>, CutError> {
                guarded(CutError::Panic, || {
                    let instance = cut::Instance::new(&graph.0, weights)?;
                    let outcome = match cut::global_minimum_cut(&instance) {
                        CutOutcome::Optimal(found) => $outcome {
                            status: CutStatus::Optimal,
                            side: found.side,
                            value: found.value,
                            infinite_edges: Vec::new(),
                        },
                        CutOutcome::Infeasible { edges } => $outcome {
                            status: CutStatus::Infeasible,
                            side: Vec::new(),
                            value: <$cost as Cost>::ZERO,
                            infinite_edges: edge_ids(&edges),
                        },
                    };
                    Ok(Box::new(outcome))
                })
            }
        };
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cut_tree {
        ($cost:ty, $tree:ident, $solve:ident) => {
            /// A cut tree rooted at node 0. Entry `i` of `children`, `parents` and
            /// `values` is the tree edge above node `i + 1`.
            ///
            /// On `double` its cuts are minimum only up to rounding. They are true
            /// minima, and its values and total exact, when the weights are
            /// integers and 2T, with T as `CutTreeError::Overflow` defines it, is
            /// below 2^53.
            #[diplomat::opaque]
            pub struct $tree {
                tree: cut_tree::CutTree<$cost>,
                children: Vec<u32>,
                parents: Vec<u32>,
                values: Vec<$cost>,
            }

            impl $tree {
                pub fn children<'a>(&'a self) -> &'a [u32] {
                    &self.children
                }

                pub fn parents<'a>(&'a self) -> &'a [u32] {
                    &self.parents
                }

                /// The value of a minimum cut between the ends of each tree edge, up
                /// to rounding on `double`.
                pub fn values<'a>(&'a self) -> &'a [$cost] {
                    &self.values
                }

                /// The sum of `values`, in that order.
                pub fn total(&self) -> $cost {
                    self.tree.total
                }

                /// The value of a minimum cut between `first` and `second`, up to
                /// rounding on `double`, or none if they are one node or the tree
                /// does not hold them both.
                pub fn minimum_cut(&self, first: u32, second: u32) -> Option<$cost> {
                    self.tree.minimum_cut(NodeId::new(first), NodeId::new(second))
                }

                /// The subtree of `child`, which is a minimum cut between it and its
                /// parent, up to rounding on `double`, or none if no tree edge has
                /// that child.
                pub fn side(&self, child: u32) -> Option<Box<Subtree>> {
                    let side = self.tree.side(NodeId::new(child))?;
                    Some(Box::new(Subtree(side)))
                }
            }

            /// Finds a cut tree of `graph` with Gusfield's algorithm. `weights` has
            /// one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "minimum_cut_tree")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$tree>, CutTreeError> {
                guarded(CutTreeError::Panic, || {
                    let instance = cut_tree::Instance::new(&graph.0, weights)?;
                    let tree = cut_tree::minimum_cut_tree(&instance);
                    Ok(Box::new($tree {
                        children: tree.edges.iter().map(|edge| edge.child.index() as u32).collect(),
                        parents: tree.edges.iter().map(|edge| edge.parent.index() as u32).collect(),
                        values: tree.edges.iter().map(|edge| edge.value).collect(),
                        tree,
                    }))
                })
            }
        };
    }

    bind_forest!(i64, Int64Forest, minimum_spanning_forest_int64);
    bind_forest!(f64, Float64Forest, minimum_spanning_forest_float64);
    bind_flow!(i64, Int64FlowWorkspace);
    bind_flow!(f64, Float64FlowWorkspace);
    bind_cut!(i64, Int64CutOutcome, global_minimum_cut_int64);
    bind_cut!(f64, Float64CutOutcome, global_minimum_cut_float64);
    bind_cut_tree!(i64, Int64CutTree, minimum_cut_tree_int64);
    bind_cut_tree!(f64, Float64CutTree, minimum_cut_tree_float64);
}
