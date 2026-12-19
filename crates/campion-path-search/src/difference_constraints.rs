//! Feasible potentials of a growing system of difference constraints, repaired per
//! added constraint and undone back to a mark.
//!
//! A [`DifferenceConstraint`] says x_to − x_from ≤ weight. [`DifferenceConstraints`]
//! holds a feasible system of them over a fixed number of nodes, together with
//! [`potentials`](DifferenceConstraints::potentials) that satisfy every constraint.
//! [`add`](DifferenceConstraints::add) either accepts a constraint and repairs the
//! potentials, or rejects it with a path of present constraints that the rejected one
//! closes into a cycle of negative total weight. A rejection leaves the constraints, the
//! potentials and every [`Mark`] as they were. [`rollback`](DifferenceConstraints::rollback)
//! removes the constraints added since a mark, in LIFO order, as
//! [`RollbackUnionFind`](campion_graph::RollbackUnionFind) does for unions:
//!
//! ```
//! use campion_path_search::difference_constraints::{
//!     Addition, DifferenceConstraint, DifferenceConstraints, EdgeId, NodeId,
//! };
//!
//! let (a, b, c) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
//! let mut system = DifferenceConstraints::new(3, 10)?;
//!
//! // b − a ≤ −3, then c − b ≤ −2.
//! assert_eq!(system.add(DifferenceConstraint { from: a, to: b, weight: -3 })?, Addition::Accepted);
//! let mark = system.mark();
//! assert_eq!(system.add(DifferenceConstraint { from: b, to: c, weight: -2 })?, Addition::Accepted);
//! assert_eq!(system.potentials(), [0, -3, -5]);
//!
//! // a − c ≤ 4 closes a cycle of weight −1 with the two constraints before it.
//! let closing = DifferenceConstraint { from: c, to: a, weight: 4 };
//! let path = [EdgeId::new(0), EdgeId::new(1)];
//! assert_eq!(system.add(closing)?, Addition::Rejected { path: &path });
//!
//! // Without c − b ≤ −2, the same constraint fits.
//! system.rollback(mark);
//! assert_eq!(system.add(closing)?, Addition::Accepted);
//! assert_eq!(system.constraints().len(), 2);
//! assert_eq!(mark.constraint_count(), 1);
//!
//! // The constraints leaving a, and those entering it, newest first.
//! assert_eq!(system.outgoing(a).collect::<Vec<_>>(), [EdgeId::new(0)]);
//! assert_eq!(system.incoming(a).collect::<Vec<_>>(), [EdgeId::new(1)]);
//!
//! // a − c ≤ 4 and b − a ≤ −3 give b − c ≤ 1, but before `mark` only b − a ≤ −3 was
//! // present.
//! let now = system.mark();
//! let path = [EdgeId::new(1), EdgeId::new(0)];
//! assert_eq!(system.bounded_path(c, b, 1, now), Some(path.as_slice()));
//! assert_eq!(system.bounded_path(c, b, 1, mark), None);
//! assert_eq!(system.bounded_path(a, b, -3, mark), Some([EdgeId::new(0)].as_slice()));
//! assert_eq!(system.bounded_path(a, b, -4, mark), None);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A constraint's [`EdgeId`] is its index in
//! [`constraints`](DifferenceConstraints::constraints), which lasts while it is present.
//! [`outgoing`](DifferenceConstraints::outgoing) and
//! [`incoming`](DifferenceConstraints::incoming) list the present constraints at a node,
//! so the constraints form a graph on the nodes. The module re-exports [`NodeId`] and
//! [`EdgeId`] from `campion_graph`.
//! [`bounded_path`](DifferenceConstraints::bounded_path) finds a path of constraints
//! older than a mark whose weight is at most a bound, which explains why the difference
//! between its ends was already bounded at that mark.
//! [`check_bounded_path`](DifferenceConstraints::check_bounded_path) confirms such a path
//! without searching, for a host that keeps the ids.
//! A node may have several constraints to another, and a self-loop of negative weight is
//! rejected with an empty path. Removing constraints never makes feasible potentials
//! infeasible, so a rollback keeps the current ones.
//!
//! [`DenseDifferenceConstraints`] instead keeps every shortest distance for systems
//! of at most 512 nodes. It reports changed pairs after each accepted addition and
//! uses immutable distance versions for historical explanations. It shares the
//! constraint, id and count-based mark contracts with the sparse workspace.
//!
//! These workspaces are building blocks for propagators of precedences and
//! difference logic. The host decides which bounds to propagate.
//!
//! # The algorithm
//!
//! Each addition runs the repair of Cotton and Maler. With potentials p that satisfy the
//! present constraints, every constraint from x to y has a reduced weight
//! p(x) + weight − p(y) that is not negative. A new constraint from u to v whose reduced
//! weight δ is not negative changes no potential. Otherwise Dijkstra's algorithm runs
//! from v on reduced weights, starting at δ, and goes only as far as the sum stays
//! negative. Each node x it settles at a negative sum falls by that sum, and the node is
//! counted in [`relabels`](DifferenceConstraints::relabels). No other node changes. If
//! the search reaches u at a negative sum, the path to u and the new constraint form a
//! cycle of negative weight, so the constraint is rejected. The search writes the
//! potentials only once it has finished without a conflict.
//!
//! The repair takes O((r + m_r) log m) time, where r nodes fall and m_r constraints leave
//! them, among m constraints. The search uses a [`FourAryHeap`] with lazy deletion and
//! breaks ties by node id, so results are deterministic. Every per-node and per-search
//! buffer lives in the workspace, so once warm, additions, rollbacks and path queries
//! that stay within the number of constraints the workspace has already held allocate
//! nothing.
//!
//! - S. Cotton and O. Maler, Fast and flexible difference constraint propagation for
//!   DPLL(T), SAT 2006.
//! - A. Schutt and P. J. Stuckey, Incremental satisfiability and implication for UTVPI
//!   constraints, INFORMS Journal on Computing 22, 2010.
//!
//! # Range and the bound on potentials
//!
//! [`DifferenceConstraints::new`] takes a weight limit W, and
//! [`add`](DifferenceConstraints::add) refuses a weight of magnitude above it as
//! [`ConstraintError::Overflow`]. Let k be 4n rounded up to a power of two for n nodes,
//! or 4 with no nodes, as in the [range rule of `single_source`](crate::single_source#range).
//! `new` refuses a limit with kW ≥ `i64::MAX` as [`Overflow`], so the largest limit it
//! accepts is `i64::MAX as u64 / k`: 2⁶⁰ − 1 for two nodes.
//!
//! Let B = kW / 2, which is at least 2nW. Every potential stays within [−B, 0]:
//!
//! 1. Potentials start at zero and only fall, in a repair. A rollback keeps them.
//! 2. When a repair would lower a potential below −B, the workspace instead recomputes
//!    every potential: it starts again from zero and repairs the present constraints and
//!    the added one in the order they were added. If the added constraint conflicts, it
//!    is rejected and the old potentials stay; otherwise the recomputed potentials
//!    replace them. Either way this counts in
//!    [`recomputations`](DifferenceConstraints::recomputations), not in
//!    [`relabels`](DifferenceConstraints::relabels).
//! 3. A recomputation stays within the bound. Starting each node at zero is the same as
//!    a virtual source with an arc of weight zero to every node, and the repair of an
//!    addition from shortest distances gives the shortest distances of the larger system.
//!    So after each step of the replay every potential is a shortest distance along a
//!    simple path, at least −(n − 1)W. In the last step, when the added constraint is
//!    infeasible, the search never passes u, so every value it considers is at least
//!    −(2n − 1)W, above −B.
//!
//! Then every sum in a repair is at least −B − W and every reduced weight is at most
//! B + W in magnitude, both below kW, so no sum overflows.
//!
//! Alternately adding x₁ − x₀ ≤ −W and x₀ − x₁ ≤ −W, with a rollback after each, lowers
//! a potential by W per addition, so it triggers a recomputation after about B / W
//! additions.

mod dense;
pub use dense::{DenseAddition, DenseDifferenceConstraints, DenseError, DistanceChange};

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::FourAryHeap;
pub use campion_graph::{EdgeId, NodeId};

/// The constraint x_to − x_from ≤ weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DifferenceConstraint {
    pub from: NodeId,
    pub to: NodeId,
    pub weight: i64,
}

/// What [`add`](DifferenceConstraints::add) did with a constraint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Addition<'w> {
    /// The constraint is part of the system and the potentials satisfy it.
    Accepted,
    /// The constraint was left out, because `path`, a walk of present constraints from
    /// its `to` back to its `from`, closes with it into a cycle of negative total weight.
    /// A negative self-loop gives an empty path. The path borrows the workspace, so a
    /// rejection allocates nothing.
    Rejected { path: &'w [EdgeId] },
}

/// Why [`add`](DifferenceConstraints::add) refused a constraint. A refusal leaves the
/// workspace unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstraintError {
    /// The workspace has no node `node`.
    UnknownNode { node: NodeId, nodes: u32 },
    /// The magnitude of `weight` is above the workspace's weight limit, as the
    /// [module documentation](self#range-and-the-bound-on-potentials) describes.
    Overflow { weight: i64, limit: u64 },
}

impl Display for ConstraintError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode { node, nodes } => {
                write!(
                    formatter,
                    "the workspace has {nodes} nodes and no node {}",
                    node.index()
                )
            }
            Self::Overflow { weight, limit } => {
                write!(formatter, "the weight {weight} is beyond the limit {limit}")
            }
        }
    }
}

impl Error for ConstraintError {}

/// Why [`check_bounded_path`](DifferenceConstraints::check_bounded_path) refused a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathViolation {
    /// Constraint `id` is not older than the mark, which covers `constraints`
    /// constraints.
    AfterMark { id: EdgeId, constraints: usize },
    /// The first constraint, `id`, does not leave the source.
    WrongStart { id: EdgeId },
    /// Constraint `id` does not leave the node where the one before it ends.
    BrokenWalk { id: EdgeId },
    /// The path ends at `end` rather than at the target. An empty path ends at the
    /// source.
    WrongEnd { end: NodeId },
    /// The total weight of the path is above the bound.
    AboveBound { weight: i128, bound: i64 },
}

impl Display for PathViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AfterMark { id, constraints } => write!(
                formatter,
                "constraint {} is not among the {constraints} older than the mark",
                id.index()
            ),
            Self::WrongStart { id } => write!(formatter, "constraint {} does not leave the source", id.index()),
            Self::BrokenWalk { id } => write!(
                formatter,
                "constraint {} does not leave where the one before it ends",
                id.index()
            ),
            Self::WrongEnd { end } => write!(formatter, "the path ends at node {}, not the target", end.index()),
            Self::AboveBound { weight, bound } => {
                write!(formatter, "the path weighs {weight}, above the bound {bound}")
            }
        }
    }
}

impl Error for PathViolation {}

/// The weight limit is too large for the number of nodes, as the
/// [module documentation](self#range-and-the-bound-on-potentials) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow;

impl Display for Overflow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the weight limit could overflow i64 for this many nodes")
    }
}

impl Error for Overflow {}

/// A point in a sparse or dense difference-constraint workspace's history.
/// A mark belongs to the workspace that created it and its active history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mark(usize);

impl Mark {
    /// Returns how many constraints the mark covers: the length of
    /// that workspace's constraint slice when it was taken.
    pub fn constraint_count(self) -> usize {
        self.0
    }
}

/// A feasible system of difference constraints and potentials that satisfy it, as the
/// [module documentation](self) describes.
#[derive(Debug, Clone)]
pub struct DifferenceConstraints {
    graph: ConstraintGraph,
    potentials: Vec<i64>,
    // Where a recomputation builds new potentials, so that a conflict keeps the old ones.
    spare_potentials: Vec<i64>,
    scratch: SearchScratch,
    weight_limit: u64,
    // −B, the lowest potential the workspace keeps.
    floor: i64,
    relabels: u64,
    recomputations: u64,
}

impl DifferenceConstraints {
    /// Creates a workspace of `node_count` nodes, no constraints and every potential
    /// zero, which accepts weights of magnitude up to `weight_limit`.
    ///
    /// Returns [`Overflow`] if k · `weight_limit` ≥ `i64::MAX`, with k as the
    /// [module documentation](self#range-and-the-bound-on-potentials) defines it.
    pub fn new(node_count: u32, weight_limit: u64) -> Result<Self, Overflow> {
        let k = (4 * u64::from(node_count.max(1))).next_power_of_two();
        // kW, which bounds the magnitude of every sum the workspace forms.
        let span = u128::from(k) * u128::from(weight_limit);
        if span >= i64::MAX as u128 {
            return Err(Overflow);
        }
        let nodes = node_count as usize;
        Ok(Self {
            graph: ConstraintGraph::new(nodes),
            potentials: vec![0; nodes],
            spare_potentials: vec![0; nodes],
            scratch: SearchScratch::new(nodes),
            weight_limit,
            floor: -((span / 2) as i64),
            relabels: 0,
            recomputations: 0,
        })
    }

    /// Adds `constraint` if the system stays feasible, and repairs the potentials. If it
    /// would not, leaves the system, its potentials and its marks unchanged and returns
    /// the negative cycle that the constraint closes.
    ///
    /// Returns [`ConstraintError`] for an unknown node or a weight beyond the limit.
    ///
    /// Panics if the workspace already holds 2³² constraints.
    pub fn add(&mut self, constraint: DifferenceConstraint) -> Result<Addition<'_>, ConstraintError> {
        self.validate(constraint)?;
        let added = self.graph.push(constraint);
        let accepted = match self
            .scratch
            .repair(&self.graph, &mut self.potentials, added, self.floor)
        {
            RepairOutcome::Repaired { relabelled } => {
                self.relabels += relabelled;
                true
            }
            RepairOutcome::Conflict => false,
            RepairOutcome::BoundExceeded => self.recompute(),
        };
        if !accepted {
            self.graph.pop();
            return Ok(Addition::Rejected {
                path: &self.scratch.path,
            });
        }
        Ok(Addition::Accepted)
    }

    /// Returns a mark of the current constraints.
    pub fn mark(&self) -> Mark {
        Mark(self.graph.constraints.len())
    }

    /// Removes every constraint added since `mark` and keeps the potentials, which stay
    /// feasible. Marks taken after `mark` become invalid; marks taken before it stay
    /// valid.
    ///
    /// Panics if `mark` is later than the current constraints, as it is after rolling
    /// back past it.
    pub fn rollback(&mut self, mark: Mark) {
        self.assert_not_rolled_back(mark);
        while self.graph.constraints.len() > mark.0 {
            self.graph.pop();
        }
    }

    /// Returns a potential per node. Together they satisfy every present constraint, and
    /// each lies in [−B, 0], with B as the
    /// [module documentation](self#range-and-the-bound-on-potentials) defines it.
    pub fn potentials(&self) -> &[i64] {
        &self.potentials
    }

    /// Returns the present constraints, indexed by their [`EdgeId`], oldest first.
    pub fn constraints(&self) -> &[DifferenceConstraint] {
        &self.graph.constraints
    }

    /// Returns the ids of the present constraints from `node`, newest first, that is in
    /// decreasing [`EdgeId`] order.
    ///
    /// Panics if the workspace has no node `node`.
    pub fn outgoing(&self, node: NodeId) -> impl Iterator<Item = EdgeId> + '_ {
        self.graph.outgoing(node)
    }

    /// Returns the ids of the present constraints to `node`, newest first, that is in
    /// decreasing [`EdgeId`] order.
    ///
    /// Panics if the workspace has no node `node`.
    pub fn incoming(&self, node: NodeId) -> impl Iterator<Item = EdgeId> + '_ {
        self.graph.incoming(node)
    }

    /// Returns a shortest path from `source` to `target` over the constraints older than
    /// `mark`, as constraint ids in walk order, if its total weight is at most `bound`.
    /// Returns `None` if no path among those constraints weighs at most `bound`. A source
    /// equal to the target gives the empty path when `bound` is not negative; the system
    /// has no negative cycle, so nothing else can be shorter.
    ///
    /// Each id in the path is below [`Mark::constraint_count`]. The path is a witness for
    /// x_target − x_source ≤ `bound` that uses only constraints present when `mark` was
    /// taken. It borrows the workspace, so once warm, a query allocates nothing.
    ///
    /// The search runs Dijkstra's algorithm on the reduced weights of the current
    /// [`potentials`](Self::potentials), which satisfy the older constraints too, and stops
    /// at the target or once every remaining path exceeds `bound`.
    ///
    /// Panics if the workspace has no node `source` or `target`. Like
    /// [`rollback`](Self::rollback), also panics if `mark` is later than the current
    /// constraints, as it is after rolling back past it.
    pub fn bounded_path(&mut self, source: NodeId, target: NodeId, bound: i64, mark: Mark) -> Option<&[EdgeId]> {
        self.assert_not_rolled_back(mark);
        let potentials = &self.potentials;
        // The reduced weight of a path is its weight plus p(source) − p(target).
        let reduced_bound =
            i128::from(bound) + i128::from(potentials[source.index()]) - i128::from(potentials[target.index()]);
        let limit = reduced_bound.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
        let found = self
            .scratch
            .shortest_path(&self.graph, potentials, source, target, mark.0, limit);
        found.then_some(self.scratch.path.as_slice())
    }

    /// Confirms, without searching, that `path` witnesses x_target − x_source ≤ `bound`
    /// at `mark`, as a path from [`bounded_path`](Self::bounded_path) does: a walk from
    /// `source` to `target` over constraints older than `mark` whose total weight is at
    /// most `bound`. The empty path is a witness only when `source` equals `target` and
    /// `bound` is not negative. The walk need not be a shortest one, and its weight is
    /// summed in `i128`, so a long walk of large weights does not overflow.
    ///
    /// A host that keeps the ids of a returned path as an explanation can check them
    /// again while the mark is valid.
    ///
    /// ```
    /// use campion_path_search::difference_constraints::{
    ///     DifferenceConstraint, DifferenceConstraints, EdgeId, NodeId, PathViolation,
    /// };
    ///
    /// let (a, b) = (NodeId::new(0), NodeId::new(1));
    /// let mut system = DifferenceConstraints::new(2, 10)?;
    /// system.add(DifferenceConstraint { from: a, to: b, weight: -3 })?;
    /// let mark = system.mark();
    ///
    /// let path = [EdgeId::new(0)];
    /// assert_eq!(system.check_bounded_path(a, b, -3, mark, &path), Ok(()));
    /// assert_eq!(
    ///     system.check_bounded_path(a, b, -4, mark, &path),
    ///     Err(PathViolation::AboveBound { weight: -3, bound: -4 })
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// Returns the first [`PathViolation`] along the path.
    ///
    /// Panics if the workspace has no node `source` or `target`, or if `mark` is later
    /// than the current constraints, as [`bounded_path`](Self::bounded_path) does.
    pub fn check_bounded_path(
        &self,
        source: NodeId,
        target: NodeId,
        bound: i64,
        mark: Mark,
        path: &[EdgeId],
    ) -> Result<(), PathViolation> {
        self.assert_not_rolled_back(mark);
        let nodes = self.potentials.len();
        for end in [source, target] {
            assert!(
                end.index() < nodes,
                "the workspace has {nodes} nodes and no node {}",
                end.index()
            );
        }
        let mut node = source;
        let mut weight = 0_i128;
        for (position, &id) in path.iter().enumerate() {
            if id.index() >= mark.0 {
                return Err(PathViolation::AfterMark {
                    id,
                    constraints: mark.0,
                });
            }
            let constraint = self.graph.constraints[id.index()];
            if constraint.from != node {
                return Err(if position == 0 {
                    PathViolation::WrongStart { id }
                } else {
                    PathViolation::BrokenWalk { id }
                });
            }
            node = constraint.to;
            weight += i128::from(constraint.weight);
        }
        if node != target {
            return Err(PathViolation::WrongEnd { end: node });
        }
        if weight > i128::from(bound) {
            return Err(PathViolation::AboveBound { weight, bound });
        }
        Ok(())
    }

    /// Returns how many times a repair has lowered a node's potential, recomputations
    /// excluded.
    pub fn relabels(&self) -> u64 {
        self.relabels
    }

    /// Returns how many times the bound on potentials made the workspace recompute them,
    /// whether or not the addition was then accepted.
    pub fn recomputations(&self) -> u64 {
        self.recomputations
    }

    fn assert_not_rolled_back(&self, mark: Mark) {
        assert!(
            mark.0 <= self.graph.constraints.len(),
            "mark {mark:?} has been rolled back"
        );
    }

    fn validate(&self, constraint: DifferenceConstraint) -> Result<(), ConstraintError> {
        let nodes = self.potentials.len() as u32;
        for node in [constraint.from, constraint.to] {
            if node.index() >= self.potentials.len() {
                return Err(ConstraintError::UnknownNode { node, nodes });
            }
        }
        if constraint.weight.unsigned_abs() > self.weight_limit {
            return Err(ConstraintError::Overflow {
                weight: constraint.weight,
                limit: self.weight_limit,
            });
        }
        Ok(())
    }

    /// Recomputes the potentials from zero by repairing every constraint in the order it
    /// was added, the last one included. Returns whether the last one was feasible; only
    /// then do the new potentials replace the current ones.
    fn recompute(&mut self) -> bool {
        self.recomputations += 1;
        self.spare_potentials.fill(0);
        self.graph.unlink_all();
        let count = self.graph.constraints.len();
        for index in 0..count {
            let id = edge_id(index);
            self.graph.link(id);
            match self
                .scratch
                .repair(&self.graph, &mut self.spare_potentials, id, self.floor)
            {
                RepairOutcome::Repaired { .. } => {}
                RepairOutcome::Conflict => {
                    assert_eq!(index + 1, count, "the constraints before the added one are feasible");
                    return false;
                }
                RepairOutcome::BoundExceeded => {
                    unreachable!("replayed potentials are shortest distances, which stay above the floor")
                }
            }
        }
        std::mem::swap(&mut self.potentials, &mut self.spare_potentials);
        true
    }
}

fn edge_id(index: usize) -> EdgeId {
    EdgeId::new(u32::try_from(index).expect("a workspace holds at most 2³² constraints"))
}

/// The constraints, with each node's outgoing and incoming constraints linked newest
/// first, so that linking or unlinking the newest constraint takes constant time.
#[derive(Debug, Clone)]
struct ConstraintGraph {
    constraints: Vec<DifferenceConstraint>,
    first_out: Vec<Option<EdgeId>>,
    next_out: Vec<Option<EdgeId>>,
    first_in: Vec<Option<EdgeId>>,
    next_in: Vec<Option<EdgeId>>,
}

impl ConstraintGraph {
    fn new(nodes: usize) -> Self {
        Self {
            constraints: Vec::new(),
            first_out: vec![None; nodes],
            next_out: Vec::new(),
            first_in: vec![None; nodes],
            next_in: Vec::new(),
        }
    }

    fn push(&mut self, constraint: DifferenceConstraint) -> EdgeId {
        let id = edge_id(self.constraints.len());
        self.constraints.push(constraint);
        self.next_out.push(None);
        self.next_in.push(None);
        self.link(id);
        id
    }

    /// Removes the newest constraint, which heads the lists of both its nodes.
    fn pop(&mut self) {
        let constraint = self.constraints.pop().expect("a constraint to remove");
        let next_out = self.next_out.pop().expect("one outgoing link per constraint");
        let next_in = self.next_in.pop().expect("one incoming link per constraint");
        self.first_out[constraint.from.index()] = next_out;
        self.first_in[constraint.to.index()] = next_in;
    }

    /// Puts constraint `id` at the head of the lists of both its nodes.
    fn link(&mut self, id: EdgeId) {
        let DifferenceConstraint { from, to, .. } = self.constraints[id.index()];
        self.next_out[id.index()] = self.first_out[from.index()];
        self.first_out[from.index()] = Some(id);
        self.next_in[id.index()] = self.first_in[to.index()];
        self.first_in[to.index()] = Some(id);
    }

    fn unlink_all(&mut self) {
        self.first_out.fill(None);
        self.first_in.fill(None);
    }

    fn outgoing(&self, node: NodeId) -> impl Iterator<Item = EdgeId> + '_ {
        std::iter::successors(self.first_out[node.index()], |id| self.next_out[id.index()])
    }

    fn incoming(&self, node: NodeId) -> impl Iterator<Item = EdgeId> + '_ {
        std::iter::successors(self.first_in[node.index()], |id| self.next_in[id.index()])
    }
}

enum RepairOutcome {
    /// The potentials satisfy every linked constraint, and `relabelled` of them fell.
    Repaired { relabelled: u64 },
    /// The added constraint closes a negative cycle, whose path is in
    /// [`SearchScratch::path`]. No potential changed.
    Conflict,
    /// A potential would fall below the floor. No potential changed.
    BoundExceeded,
}

/// The buffers of a repair or a path query, kept between calls so that a warm search
/// allocates nothing.
#[derive(Debug, Clone)]
struct SearchScratch {
    // Reached nodes by (key, node id), lowest first. In a repair the key is how far the
    // node's potential falls; in a path query it is its reduced distance from the source.
    heap: FourAryHeap<(i64, NodeId)>,
    // A node's entries in `keys` and `parents` hold for this search only if its stamp is
    // the current epoch, so a search clears nothing per node.
    stamps: Vec<u32>,
    epoch: u32,
    keys: Vec<i64>,
    parents: Vec<EdgeId>,
    settled: Vec<NodeId>,
    // The conflict of the last repair, or the path of the last query.
    path: Vec<EdgeId>,
}

impl SearchScratch {
    fn new(nodes: usize) -> Self {
        Self {
            heap: FourAryHeap::new(),
            stamps: vec![0; nodes],
            epoch: 0,
            keys: vec![0; nodes],
            parents: vec![EdgeId::new(0); nodes],
            settled: Vec::with_capacity(nodes),
            path: Vec::with_capacity(nodes),
        }
    }

    /// Makes `potentials`, which satisfy every linked constraint but `added`, satisfy
    /// `added` too, lowering no potential below `floor`. Writes `potentials` only when it
    /// returns [`RepairOutcome::Repaired`].
    fn repair(&mut self, graph: &ConstraintGraph, potentials: &mut [i64], added: EdgeId, floor: i64) -> RepairOutcome {
        let DifferenceConstraint { from, to, weight } = graph.constraints[added.index()];
        let lowered_to = potentials[from.index()] + weight;
        let to_drop = lowered_to - potentials[to.index()];
        if to_drop >= 0 {
            return RepairOutcome::Repaired { relabelled: 0 };
        }
        self.path.clear();
        if from == to {
            return RepairOutcome::Conflict;
        }
        if lowered_to < floor {
            return RepairOutcome::BoundExceeded;
        }
        self.start(graph.constraints.len());
        self.reach(to, to_drop, added);
        while let Some((drop, node)) = self.heap.pop() {
            if drop != self.keys[node.index()] {
                continue;
            }
            self.settled.push(node);
            let lowered = potentials[node.index()] + drop;
            for id in graph.outgoing(node) {
                let next = graph.constraints[id.index()];
                let next_lowered = lowered + next.weight;
                let next_drop = next_lowered - potentials[next.to.index()];
                if next_drop >= 0 || !self.improves(next.to, next_drop) {
                    continue;
                }
                if next.to == from {
                    self.trace_path(graph, id, to);
                    return RepairOutcome::Conflict;
                }
                if next_lowered < floor {
                    return RepairOutcome::BoundExceeded;
                }
                self.reach(next.to, next_drop, id);
            }
        }
        for node in &self.settled {
            potentials[node.index()] += self.keys[node.index()];
        }
        RepairOutcome::Repaired {
            relabelled: self.settled.len() as u64,
        }
    }

    /// Records in `path` a shortest path from `source` to `target` over the constraints
    /// with ids below `count`, if its reduced weight is at most `limit`, and returns
    /// whether it found one. `potentials` must satisfy those constraints, so that every
    /// reduced weight is non-negative and Dijkstra's algorithm is exact.
    fn shortest_path(
        &mut self,
        graph: &ConstraintGraph,
        potentials: &[i64],
        source: NodeId,
        target: NodeId,
        count: usize,
        limit: i64,
    ) -> bool {
        self.path.clear();
        if limit < 0 {
            return false;
        }
        if source == target {
            return true;
        }
        self.start(count);
        // The source has no parent; a trace stops before reading it.
        self.stamps[source.index()] = self.epoch;
        self.keys[source.index()] = 0;
        self.heap.push((0, source));
        while let Some((distance, node)) = self.heap.pop() {
            if distance != self.keys[node.index()] {
                continue;
            }
            if node == target {
                self.trace_path(graph, self.parents[target.index()], source);
                return true;
            }
            // Reduced distances only grow along a path, so a node beyond `limit` leads
            // to no path within it. The search reaches no such node, so a settled
            // target is within `limit`.
            let shifted = distance + potentials[node.index()];
            for id in graph.outgoing(node).skip_while(|id| id.index() >= count) {
                let next = graph.constraints[id.index()];
                let next_distance = shifted + next.weight - potentials[next.to.index()];
                if next_distance <= limit && self.improves(next.to, next_distance) {
                    self.reach(next.to, next_distance, id);
                }
            }
        }
        false
    }

    /// Begins a search over a graph of `constraints` constraints. Each constraint pushes
    /// at most one copy, so the reserve keeps lazy deletion from allocating once warm.
    fn start(&mut self, constraints: usize) {
        if self.epoch == u32::MAX {
            self.stamps.fill(0);
            self.epoch = 0;
        }
        self.epoch += 1;
        self.heap.clear();
        self.heap.reserve(constraints + 1);
        self.settled.clear();
    }

    fn improves(&self, node: NodeId, drop: i64) -> bool {
        self.stamps[node.index()] != self.epoch || drop < self.keys[node.index()]
    }

    fn reach(&mut self, node: NodeId, drop: i64, parent: EdgeId) {
        self.stamps[node.index()] = self.epoch;
        self.keys[node.index()] = drop;
        self.parents[node.index()] = parent;
        self.heap.push((drop, node));
    }

    /// Records the path of parents from `start` to the tail of `last`, followed by
    /// `last`.
    fn trace_path(&mut self, graph: &ConstraintGraph, last: EdgeId, start: NodeId) {
        self.path.push(last);
        let mut node = graph.constraints[last.index()].from;
        while node != start {
            let parent = self.parents[node.index()];
            self.path.push(parent);
            node = graph.constraints[parent.index()].from;
        }
        self.path.reverse();
    }
}
