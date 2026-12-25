//! Minimum-cost assignment.
//!
//! An assignment is a matching of a bipartite graph that covers every node of its
//! smaller side, and this module finds one of least total cost. With equal sides
//! it is a perfect matching. On a tie, the left side, or the matrix rows, count as
//! the smaller side.
//!
//! There are two forms of input. [`minimum_assignment`] takes a [`Graph`], its
//! [`Sides`] and a cost per [`EdgeId`], which suits sparse problems.
//! [`dense_minimum_assignment`] takes a row-major matrix of costs. Matrix row `r` is
//! then node `r` and matrix column `c` is node `rows + c`, and a witness or a
//! [`Violation`] uses those numbers, so both forms share [`AssignmentOutcome`] and
//! [`Violation`]. Any [`Cost`] type serves, and costs may be negative.
//!
//! - An infinite cost forbids its pair, so the pair is absent.
//! - NaN and negative infinity are refused as [`AssignmentError::InvalidCost`], even
//!   on a self-loop.
//! - A self-loop is inert and is never chosen.
//! - Parallel edges stay distinct, and a result names the cheapest of a pair's
//!   edges, with the lowest id on equal costs.
//! - Zero nodes on either side give an optimal result with no pairs and cost zero.
//! - If no assignment covers the smaller side, the outcome is
//!   [`AssignmentOutcome::Infeasible`], so a node of that side with no finite edge
//!   gives that outcome.
//!
//! The result is a function of the input, so a repeated call returns the same
//! result. Permuting the edges can change which of several optimal assignments
//! comes back. With `i64` the cost stays the same. With `f64` it can differ by
//! rounding, because totals are summed in id or row order.
//!
//! These solves run to completion, so they take no limits. [`AssignmentWorkspace`]
//! and [`DenseAssignmentWorkspace`] repeat them without allocating, and solve again
//! from the last result after some costs change, as
//! [Workspaces and reoptimisation](#workspaces-and-reoptimisation) describes. From an
//! optimal result they also give the least cost of an assignment that uses each pair,
//! as [Forced-pair costs](#forced-pair-costs) describes. [`bottleneck_assignment`]
//! minimises the largest pair cost instead of the total, as
//! [Bottleneck assignment](#bottleneck-assignment) describes, and
//! [`k_best_assignments`] lists the k cheapest assignments, as
//! [K-best assignments](#k-best-assignments) describes.
//!
//! # The algorithm
//!
//! Jonker and Volgenant's initialisation matches most rows cheaply, as
//! [Initialisation](#initialisation) describes, and then one shortest augmenting path
//! search runs from each node of the smaller side that it left free, on reduced
//! costs. Each search keeps a list of the columns it has reached, so dense and sparse
//! input share one loop. For r nodes on the smaller side and c on the larger, this
//! takes O(r²c) time on a matrix, and O(r(m + rc)) on a graph of m edges. A search
//! that fails gives the Hall violator of an infeasible outcome at no extra cost.
//! Negative costs need no shift, and no step recurses.
//!
//! The searches follow SciPy's `rectangular_lsap.cpp`, the form that Crouse describes,
//! with a list of reached columns in place of its list of remaining ones. A matrix with
//! more rows than columns is transposed first, as SciPy does.
//!
//! - D. F. Crouse, On implementing 2D rectangular assignment algorithms, IEEE
//!   Transactions on Aerospace and Electronic Systems 52(4), 2016.
//! - R. Jonker and A. Volgenant, A shortest augmenting path algorithm for dense and
//!   sparse linear assignment problems, Computing 38(4), 1987.
//!
//! # Initialisation
//!
//! Take the smaller side as rows and the larger as columns. On a square problem the
//! initialisation has three steps:
//!
//! 1. Column reduction gives each column the least cost into it as its potential, and
//!    matches it to that cost's row, unless the row already holds a column of lower
//!    potential. Every row has potential 0.
//! 2. Reduction transfer gives each row that only one column chose the least reduced
//!    cost of its other choices as its potential, and lowers its column's potential by
//!    as much, so its pair stays tight.
//! 3. Augmenting row reduction makes two passes over the free rows. Each row takes the
//!    column of its least reduced cost, whose potential falls until the row's second
//!    least is as low, and that column's row becomes free. A row freed so is placed
//!    again at once if the potential fell, and in the next pass otherwise.
//!
//! A rectangular problem runs only the third step, from potentials of 0, because the
//! first two give potentials to free columns, which condition 3 of
//! [Checking](#checking) forbids. The third only lowers the potential of a column that
//! it matches, so the condition holds throughout.
//!
//! Each step keeps u + v ≤ c on every choice of a matched row and every matched pair
//! tight, and a row left free gets a potential of 0, so the searches start from the
//! invariants they need, and the result is optimal, with potentials that prove it. On
//! a square problem a free column can keep a potential other than 0, which no
//! condition restricts.
//!
//! On an infeasible problem the third step need not end, because potentials can fall
//! for ever. So each pass places at most r² rows again at once, and a fall that would
//! take a column's potential below −(4r − 1)M, with M as in [Range](#range), leaves the
//! row free for the searches. Those limits keep the step within the time of the
//! searches and the potentials within the range below. A row with no choice also stays
//! free. Rows matched here need no search, so `searches` counts only the rows that the
//! initialisation left free, and `scans` only the rows that their searches scanned.
//!
//! # Workspaces and reoptimisation
//!
//! [`AssignmentWorkspace`] and [`DenseAssignmentWorkspace`] are the same solves for a
//! caller that repeats them. Once a solve has warmed one up, it allocates nothing for
//! an instance no larger than one it has seen, and a result replaces the one before
//! it. After an infeasible solve only the violator has meaning.
//!
//! Their `reoptimise` solves again from the matching and potentials that the last
//! solve left, after some costs changed, in the manner of the dynamic Hungarian
//! algorithm. The instance must have the graph and sides of the last solve, or the
//! shape of its matrix, and with other sides or another shape it solves from scratch.
//! `changed` must name every node with a cost that fell or became finite, numbered as
//! above. A rise needs no declaration, and neither does a pair that became forbidden.
//! A sparse edge belongs to both its ends, so either may be named, and naming the end
//! on the smaller side frees fewer pairs.
//!
//! The repair frees the pair of each named node of the larger side, gives each named
//! node of the smaller side the highest potential that its costs allow, and frees each
//! pair that is no longer tight. A freed node of the larger side gets a potential of
//! zero, which can free further pairs whose slack into it is too small. The paper
//! instead repairs that potential from the node's costs, but a sequence of changes can
//! then drive potentials without bound, and a free node with a negative potential
//! would break condition 3 of [Checking](#checking) on a rectangular problem. With the
//! reset, the potentials meet the same conditions as after a solve from scratch, and
//! one search from each free node of the smaller side completes the assignment. So a
//! re-solve after one node of the smaller side changed often runs a single search,
//! which `searches` counts.
//!
//! A dense re-solve costs O(r) plus the changed rows and columns, the freed pairs and
//! their searches, and a tall matrix adds the O(rc) of transposing it again. A sparse
//! re-solve costs O(m) plus the searches. A re-solve gives the optimal cost of a solve
//! from scratch, but on a tie it may choose another assignment, and its `scans` count
//! only its own searches. If an undeclared cost fell, the result can be suboptimal,
//! which `check_potentials` reveals. It is still a complete assignment, an infeasible
//! outcome still has a true violator, and nothing panics. With `f64`, rounding can make
//! a tight pair look loose, which frees it needlessly and costs time but never
//! correctness.
//!
//! - G. A. Mills-Tettey, A. Stentz and M. B. Dias, The dynamic Hungarian algorithm
//!   for the assignment problem with changing costs, technical report
//!   CMU-RI-TR-07-27, Robotics Institute, Carnegie Mellon University, 2007.
//!
//! # Forced-pair costs
//!
//! The workspaces' `compute_forced_costs` gives the forced cost of every pair, which
//! is the least cost of a complete assignment that uses it, and `forced_costs` returns
//! the result. A dense result is a row-major matrix of the instance's shape. A sparse
//! result has one cost per [`EdgeId`], because forcing concerns one edge, so parallel
//! edges get their own costs, which differ by their difference in cost. A self-loop,
//! a forbidden pair and a pair that no complete assignment can use get infinity, and
//! after an infeasible result every pair does. The instance must be that of the last
//! solve or re-solve, and with other sides or another shape this solves it from
//! scratch first. A solve or a re-solve empties the result, so it is never stale.
//!
//! Take the smaller side as rows, with potentials u, and the larger as columns, with
//! potentials v, and write opt for the optimal cost. Forcing row i onto column j at
//! cost c frees j's row l and i's column k. Let D be the reduced length of the
//! shortest alternating path from l to k that avoids j, or 0 if k is j. Then the
//! forced cost is c + opt − u_i − v_j + D. Without i and j, the potentials stay
//! feasible and the rest of the assignment stays tight, so, as in a step of the
//! successive shortest path algorithm, one augmentation from l to k completes an
//! optimal assignment, and the potentials telescope along it.
//!
//! On a rectangular problem, picture one padding row per free column, which costs 0
//! to every column and has potential 0. Condition 3 of [Checking](#checking) makes the
//! potentials those of this square problem, with each free column matched to a
//! padding row. The padding rows are alike, so one hub node stands for them all. A
//! path enters it through any free column and leaves it for a matched column x at a
//! reduced cost of −v_x. The hub is a node of the search, and not a shortcut taken
//! afterwards, because the shortest path to k can pass through it on the way to
//! another row.
//!
//! One Dijkstra on reduced costs from each row l, with l's column removed, gives D for
//! every row paired with l's column at once, because row i is reached only through
//! its own column. One more, from the hub, serves every free column. Each scans at
//! most r columns and the hub, so the whole takes O(r²c) time on a matrix, which is
//! O(n³) when square, and O(r(m + r²)) on a graph. Once warm, it allocates nothing.
//!
//! The costs are exact for an optimal result with its potentials. If an undeclared
//! cost fell before a re-solve, they can be wrong, and nothing panics. With `f64`,
//! rounding can make them inexact, as it can the solve.
//!
//! # Bottleneck assignment
//!
//! [`bottleneck_assignment`] finds an assignment of a [`Graph`] whose largest pair cost,
//! its bottleneck, is least. Coverage, sides, infinite costs, self-loops and parallel
//! edges mean what they mean above, and so does an infeasible outcome, whose violator
//! [`Instance::check_violator`] accepts. With no node on the smaller side the result is
//! optimal, with no pairs and a bottleneck of zero.
//!
//! A threshold t shows the pairs that cost at most t, and a complete assignment exists
//! among them for every t from the optimal bottleneck up, and for none below it. So the
//! search first finds a maximum matching of every finite pair by Hopcroft-Karp, which
//! decides feasibility, and then binary-searches the sorted distinct finite costs for
//! the least threshold whose maximum matching covers the smaller side. Each probe hides
//! or shows pairs with a [`Mask`](crate::Mask) and calls
//! [`MatchingWorkspace::repair`](crate::matching::MatchingWorkspace::repair) on the
//! matching of the previous probe. After a higher threshold that keeps the pairs still
//! shown and restores what the hidden ones cost, and after a lower one it augments
//! from a matching that is already large. With m edges and n nodes, the search takes
//! O(log m) probes of O(m) to set the mask plus at most O(m√n) to repair, after an
//! O(m log m) sort.
//!
//! The certificate has two parts. The edges, a complete assignment whose largest cost
//! is the bottleneck, show that the bottleneck is reached. A Hall violator for the pairs
//! that cost less than the bottleneck, nodes of the smaller side with fewer neighbours
//! than members along them, shows that no complete assignment avoids a pair of that
//! cost or more, so no smaller threshold suffices. The search reads it from the last
//! probe that failed, which shows exactly those pairs, as the set of nodes that
//! alternating paths reach from a free node, which
//! [`MatchingWorkspace::hall_set`](crate::matching::MatchingWorkspace::hall_set)
//! returns. If no probe failed, the bottleneck is the least cost, and any single node of
//! the smaller side is a violator. [`Instance::check_bottleneck`] confirms both parts
//! from the raw input.
//!
//! Only comparisons touch the costs, so the result is exact with `f64` too. The
//! bottleneck is a function of the input, unchanged by permuting the edges, though
//! another order can choose other edges. Entry builds an [`Instance`], so it applies
//! the [range](#range) check of the least-cost solves although no cost is summed.
//!
//! - R. S. Garfinkel, An improved algorithm for the bottleneck assignment problem,
//!   Operations Research 19(7), 1971.
//! - R. Burkard, M. Dell'Amico and S. Martello, Assignment Problems, SIAM, 2009,
//!   chapter 6.
//!
//! # K-best assignments
//!
//! [`k_best_assignments`] lists the k cheapest distinct assignments of a [`Graph`], in
//! non-decreasing order of cost. Coverage, sides, infinite costs and self-loops mean what
//! they mean above. Two assignments are distinct when their sets of edges differ, so
//! assignments that differ only in which of a pair's parallel edges they use are listed
//! apart. If fewer than k exist, the list holds them all. If none exists, the outcome is
//! infeasible, whatever k is, with a violator that [`Instance::check_violator`] accepts,
//! and with no node on the smaller side the one assignment is empty.
//!
//! The search is Murty's. A subproblem forces some edges and forbids others. Its costs
//! are those of the instance with each forbidden edge infinite, and each other edge at an
//! end of a forced edge infinite, parallel edges included, so its complete assignments are
//! exactly those of the instance that use every forced edge and no forbidden one. Once the
//! optimal assignment of a subproblem is listed, write e_1 to e_n for its edges that the
//! subproblem does not force, in ascending id order. Child t forbids e_t and forces e_1 to
//! e_(t−1). The children share no assignment, and together they hold every assignment of
//! the parent but the listed one, because another one lacks some e_t, and the first such t
//! names its child.
//!
//! A child enters the queue with a lower bound, and is solved only when it comes first. A
//! child's assignment gives e_t's end on the smaller side another edge, which avoids the
//! ends on the larger side of e_1 to e_(t−1), so it costs at least the least
//! [forced cost](#forced-pair-costs) in the parent of such an edge, and for the first child
//! that bound is exact. So the parent's forced-pair costs bound all its children at once,
//! and a solved candidate is listed only when no candidate in the queue can cost less. On
//! equal keys a solved candidate comes before a bounded one, and then the earlier one first,
//! so the order of equal costs is deterministic but follows the search.
//!
//! A child's costs only rise from its parent's, so, as Miller, Stone and Cox do, it is
//! solved from the matching and potentials of its parent's assignment, as a
//! [re-solve](#workspaces-and-reoptimisation) solves from the last result. Forbidding e_t
//! frees its pair, so one search usually completes the assignment. A forbidden edge whose
//! pair keeps a parallel edge of the same cost frees nothing, and the result takes that
//! edge. Listing an assignment restores its matching and potentials onto its subproblem,
//! which runs no search, and computes the forced-pair costs that bound its children.
//!
//! For r nodes on the smaller side, n nodes and m edges, each listed assignment costs
//! O(r(m + r²)) for its forced-pair costs and the bounds of its children, of which there
//! are at most r, and each child solved costs O(m) plus its searches, so the whole takes
//! O(kr(m + r²)) time, which is O(kN³) on a dense square graph of N nodes a side. The queue
//! holds at most kr candidates, each with at most r forced edges and k forbidden ones, and
//! a solved one also with one potential per node, so memory is O(kr(n + k)).
//!
//! [`Instance::check_k_best`] confirms that a list holds complete assignments, distinct as
//! sets of edges, in non-decreasing order of correctly summed cost. It does **not** prove
//! that they are the k cheapest, or that a shorter list holds every assignment. The
//! listed assignments together with each remaining child's bound would form such a
//! certificate, but that is design inference that no checker confirms yet, so the tests
//! compare the costs with the brute-force oracle instead.
//!
//! Each cost is summed in ascending id order and is exact with `i64`. Every subproblem only
//! raises costs to infinity, so the [range](#range) check of the instance, which bounds
//! each component of a lexicographic cost, covers it, but nothing bounds the sum of k
//! costs. With `f64` the costs can round, as a solve's can,
//! so the list can be out of order or miss an assignment, and the result is advisory.
//!
//! - K. G. Murty, An algorithm for ranking all the assignments in order of increasing cost,
//!   Operations Research 16(3), 1968.
//! - M. L. Miller, H. S. Stone and I. J. Cox, Optimizing Murty's ranked assignment method,
//!   IEEE Transactions on Aerospace and Electronic Systems 33(3), 1997.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses costs that could reach the end of the
//! range, as [`AssignmentError::Overflow`], even when the optimum would fit. With r
//! nodes on the smaller side and M the largest magnitude of a finite cost, kM must
//! stay finite, where k is 16r rounded up to a power of two. So the largest `i64`
//! magnitude accepted is 2⁵⁹ − 1 for one node, 2⁵⁷ − 1 for three and 2⁵⁶ − 1 for
//! eight. The factor of r is real, because potentials can reach 2rM. Infinite costs
//! and self-loops do not count towards M.
//!
//! For a lexicographic cost the rule also bounds each component on its own, because
//! [`Cost::plus`] saturates only the leading one and a small leading component can hide
//! a large trailing one. With M taken as the largest absolute component of a finite
//! cost, kM must stay below `i64::MAX`.
//!
//! A re-solve stays within the same bound with M taken over every instance since the
//! last solve from scratch, because each of them passed this check with the same r.
//! Forced-pair costs need no more range, because every sum that they compute stays
//! below 13rM.
//!
//! # `f64`
//!
//! The search uses no tolerance, so it always terminates, and the result is a
//! complete assignment. Rounding may leave it suboptimal. Integer costs stay exact
//! while kM, with k and M as above, is below 2⁵³, because every intermediate value
//! is then an integer that `f64` represents exactly.
//!
//! # Checking
//!
//! [`Instance`] and [`DenseInstance`] read the raw input and share nothing with the
//! search. Their [`SolutionChecker`](campion_core::SolutionChecker) implementations
//! confirm that a claim is a complete assignment of the claimed cost, and they do
//! **not** prove it optimal. [`Instance::check_potentials`] and
//! [`DenseInstance::check_potentials`] do prove that, given the potentials of a
//! result. With p the potential of a node, they require:
//!
//! 1. p(a) + p(b) ≤ c on every pair of nodes a and b with a finite cost c, parallel
//!    edges included.
//! 2. p(a) + p(b) = c on every chosen pair.
//! 3. If the sides differ in size, p ≤ 0 on every node of the larger side, and p = 0
//!    on every free node of that side.
//!
//! Write u for the potentials of the smaller side and v for those of the larger.
//! Any complete assignment A then costs at least Σu plus the v of the nodes it uses,
//! by condition 1, which is at least Σu + Σv, because v ≤ 0. The chosen assignment
//! costs exactly Σu + Σv, by conditions 2 and 3. Conditions 1 and 2 alone do not
//! prove a rectangular claim, because a free node could hold a negative potential
//! that A never pays. With equal sides no node is free and every v is paid, so
//! condition 3 is skipped, and a certificate shifted by a constant passes.
//!
//! `check_violator` proves an infeasible outcome: its nodes must be distinct, on the
//! smaller side, and have fewer neighbours than members. The side matters, because
//! the larger side need not be covered.
//!
//! These checks are exact on `i64`. With `f64` they round too, so they are advisory:
//! they can refuse a good result, and they can accept a bad one, because potentials
//! of 2¹⁰⁰ hide every cost in the rounding. They are a proof only when the costs, the
//! potentials and their sums are integers below 2⁵³.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::{EdgeId, Graph, NodeId, Sides, SidesError, View};

mod bottleneck;
mod check;
mod forced;
mod k_best;
mod search;
mod workspace;

pub use bottleneck::{BottleneckAssignment, bottleneck_assignment};
pub use check::{KBestViolation, Violation};
pub use k_best::{CostedAssignment, k_best_assignments};
pub use workspace::{AssignmentStatus, AssignmentWorkspace, DenseAssignmentWorkspace, UnknownNode};

/// Why a complete assignment's total cannot overflow.
const IN_RANGE: &str = "the range check on entry covers the total of a complete assignment";

/// An optimal assignment of a [`Graph`].
#[derive(Debug, Clone, PartialEq)]
pub struct Assignment<C> {
    /// The chosen edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// Per node, its potential, which [`Instance::check_potentials`] takes as the
    /// certificate of optimality.
    pub potentials: Vec<C>,
    /// The total cost of `edges`, summed in ascending id order.
    pub cost: C,
    /// How many nodes the searches scanned after the initialisation. Each search
    /// scans at least one, so a higher count than the number of searches means that
    /// they displaced earlier choices.
    pub scans: u64,
}

/// An optimal assignment of a cost matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct DenseAssignment<C> {
    /// Per row, its column, or `None` if it is free, which happens only when there
    /// are more rows than columns.
    pub columns: Vec<Option<u32>>,
    /// Per row, its potential. With `column_potentials`, this is the certificate
    /// that [`DenseInstance::check_potentials`] takes.
    pub row_potentials: Vec<C>,
    /// Per column, its potential.
    pub column_potentials: Vec<C>,
    /// The total cost, summed in ascending row order.
    pub cost: C,
    /// How many rows or columns the searches scanned, as [`Assignment::scans`]
    /// describes.
    pub scans: u64,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum AssignmentOutcome<A> {
    /// A least-cost assignment.
    Optimal(A),
    /// No assignment covers the smaller side. `violator` holds nodes of that side,
    /// in ascending id order, with fewer neighbours than members.
    Infeasible { violator: Vec<NodeId> },
}

/// Finds a least-cost assignment of `graph`, as the [module documentation](self)
/// describes. `costs` has one cost per edge, indexed by [`EdgeId`].
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, Instance, minimum_assignment};
/// use campion_graph::{EdgeId, Graph, NodeId, Sides};
///
/// // Both left nodes prefer right node 2, and node 0 loses the least by moving.
/// let graph = Graph::from_edges(4, &[0, 0, 1, 1], &[2, 3, 2, 3])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
/// let costs = [1_i64, 2, 1, 9];
///
/// let AssignmentOutcome::Optimal(found) = minimum_assignment(&graph, &sides, &costs)? else {
///     panic!("the graph has a perfect matching");
/// };
/// assert_eq!(found.edges, [EdgeId::new(1), EdgeId::new(2)]);
/// assert_eq!(found.cost, 3);
///
/// let instance = Instance::new(&graph, &sides, &costs)?;
/// assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
///
/// // Without its finite edges, node 1 has no partner.
/// let forbidden = [1, 2, i64::MAX, i64::MAX];
/// assert_eq!(
///     minimum_assignment(&graph, &sides, &forbidden)?,
///     AssignmentOutcome::Infeasible { violator: vec![NodeId::new(1)] },
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_assignment<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
) -> Result<AssignmentOutcome<Assignment<C>>, AssignmentError> {
    let instance = Instance::new(graph, sides, costs)?;
    let mut workspace = AssignmentWorkspace::new();
    let status = workspace.solve(&instance);
    Ok(workspace.into_outcome(status))
}

/// Finds a least-cost assignment of a matrix, as the [module documentation](self)
/// describes. `costs` holds `rows * columns` costs in row-major order.
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, DenseInstance, dense_minimum_assignment};
///
/// let costs = [4_i64, 1, 3, 2, 0, 5, 3, 2, 2];
///
/// let AssignmentOutcome::Optimal(found) = dense_minimum_assignment(3, 3, &costs)? else {
///     panic!("every pair is allowed");
/// };
/// assert_eq!(found.columns, [Some(1), Some(0), Some(2)]);
/// assert_eq!(found.cost, 5);
///
/// let instance = DenseInstance::new(3, 3, &costs)?;
/// let certified = instance.check_potentials(&found.columns, &found.row_potentials, &found.column_potentials);
/// assert_eq!(certified, Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn dense_minimum_assignment<C: Cost + Copy>(
    rows: u32,
    columns: u32,
    costs: &[C],
) -> Result<AssignmentOutcome<DenseAssignment<C>>, AssignmentError> {
    let instance = DenseInstance::new(rows, columns, costs)?;
    let mut workspace = DenseAssignmentWorkspace::new();
    let status = workspace.solve(&instance);
    Ok(workspace.into_outcome(status))
}

/// A bipartite graph with validated costs, which is the model that a claimed
/// assignment is checked against.
///
/// It borrows all three, so one graph can serve many costings. The adapter in
/// `runner` uses the file's owned `Assignment`, because a runner instance cannot
/// borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Graph,
    sides: &'a Sides,
    costs: &'a [C],
    /// How many nodes are on the right side.
    right: u32,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `sides` fits `graph`, and that `costs` holds one valid cost per
    /// edge, all of them in the range the [module documentation](self#range) gives.
    pub fn new(graph: &'a Graph, sides: &'a Sides, costs: &'a [C]) -> Result<Self, AssignmentError> {
        sides.confirm_fits(graph, View::ALL)?;
        confirm_costs(u64::from(graph.edge_count()), costs)?;
        let right = (0..graph.node_count())
            .filter(|&node| sides.is_right(NodeId::new(node)))
            .count() as u32;
        let instance = Self {
            graph,
            sides,
            costs,
            right,
        };
        confirm_range(instance.side_sizes()[0], instance.pairs().map(|pair| pair.cost))?;
        Ok(instance)
    }

    /// Returns whether the right side is the smaller side, which a tie leaves on the
    /// left.
    fn is_right_smaller(&self) -> bool {
        self.right < self.graph.node_count() - self.right
    }

    /// Returns the pair of an edge with these ends, on either side.
    fn pair_of(&self, ends: [NodeId; 2], cost: C) -> Pair<C> {
        Pair {
            ends: self.oriented(ends),
            cost,
        }
    }

    /// Returns the ends of an edge that crosses the sides, the end on the smaller side
    /// first.
    fn oriented(&self, [first, second]: [NodeId; 2]) -> [NodeId; 2] {
        if self.is_on_smaller_side(first) {
            [first, second]
        } else {
            [second, first]
        }
    }

    /// Returns this instance with `costs` in place of its own, without the checks of
    /// [`new`](Self::new). Each cost must be the instance's own or infinite, as in a
    /// subproblem that forbids edges, so those checks still hold.
    fn with_costs<'b>(&self, costs: &'b [C]) -> Instance<'b, C>
    where
        'a: 'b,
    {
        debug_assert_eq!(costs.len(), self.costs.len());
        Instance { costs, ..*self }
    }
}

impl<C: Cost + Copy> Model<C> for Instance<'_, C> {
    fn side_sizes(&self) -> [u32; 2] {
        let (right, left) = (self.right, self.graph.node_count() - self.right);
        [right.min(left), right.max(left)]
    }

    fn is_on_smaller_side(&self, node: NodeId) -> bool {
        self.sides.is_right(node) == self.is_right_smaller()
    }

    fn pairs(&self) -> impl Iterator<Item = Pair<C>> {
        zip(self.graph.edges(), self.costs)
            .filter(|&(&[first, second], cost)| first != second && !cost.is_infinite())
            .map(|(&ends, &cost)| self.pair_of(ends, cost))
    }
}

/// A cost matrix with validated costs, which is the model that a claimed assignment
/// is checked against. Row `r` is node `r` and column `c` is node `rows + c`.
#[derive(Debug, Clone, Copy)]
pub struct DenseInstance<'a, C> {
    rows: u32,
    columns: u32,
    costs: &'a [C],
}

impl<'a, C: Cost + Copy> DenseInstance<'a, C> {
    /// Checks that rows and columns together fit the `u32` range of node ids, and
    /// that `costs` holds one valid cost per pair in row-major order, all of them in
    /// the range the [module documentation](self#range) gives.
    pub fn new(rows: u32, columns: u32, costs: &'a [C]) -> Result<Self, AssignmentError> {
        let requested = u64::from(rows) + u64::from(columns);
        if u32::try_from(requested).is_err() {
            return Err(AssignmentError::TooManyNodes { requested });
        }
        confirm_costs(u64::from(rows) * u64::from(columns), costs)?;
        let finite = costs.iter().copied().filter(|cost| !cost.is_infinite());
        confirm_range(rows.min(columns), finite)?;
        Ok(Self { rows, columns, costs })
    }

    fn cost_at(&self, row: u32, column: u32) -> C {
        self.costs[row as usize * self.columns as usize + column as usize]
    }

    /// Returns the pair of a row and a column, whatever its cost.
    fn pair_at(&self, row: u32, column: u32) -> Pair<C> {
        let (row_node, column_node) = (NodeId::new(row), NodeId::new(self.rows + column));
        Pair {
            ends: if self.rows <= self.columns {
                [row_node, column_node]
            } else {
                [column_node, row_node]
            },
            cost: self.cost_at(row, column),
        }
    }

    /// Refills `transposed` with the costs in column-major order. One copy is cheap
    /// against the strided scans that it saves.
    fn transpose_into(&self, transposed: &mut Vec<C>) {
        transposed.clear();
        transposed
            .extend((0..self.columns).flat_map(|column| (0..self.rows).map(move |row| self.cost_at(row, column))));
    }
}

impl<C: Cost + Copy> Model<C> for DenseInstance<'_, C> {
    fn side_sizes(&self) -> [u32; 2] {
        [self.rows.min(self.columns), self.rows.max(self.columns)]
    }

    fn is_on_smaller_side(&self, node: NodeId) -> bool {
        (node.index() < self.rows as usize) == (self.rows <= self.columns)
    }

    fn pairs(&self) -> impl Iterator<Item = Pair<C>> {
        (0..self.rows)
            .flat_map(move |row| (0..self.columns).map(move |column| self.pair_at(row, column)))
            .filter(|pair| !pair.cost.is_infinite())
    }
}

/// What the checkers and the oracles read of either form of instance.
pub(crate) trait Model<C> {
    /// Returns the sizes of the smaller side and of the larger side.
    fn side_sizes(&self) -> [u32; 2];

    /// Returns whether `node`, which must exist, is on the side that has to be
    /// covered.
    fn is_on_smaller_side(&self, node: NodeId) -> bool;

    /// Returns every pair that an assignment may use. A self-loop and an infinite
    /// cost are not pairs, and parallel edges are one pair each.
    fn pairs(&self) -> impl Iterator<Item = Pair<C>>;

    fn node_count(&self) -> u32 {
        let [smaller, larger] = self.side_sizes();
        smaller + larger
    }
}

/// A pair that an assignment may use.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair<C> {
    /// The end on the smaller side, then the end on the larger side.
    pub ends: [NodeId; 2],
    pub cost: C,
}

/// Confirms that `costs` holds `expected` valid costs.
fn confirm_costs<C: Cost + Copy>(expected: u64, costs: &[C]) -> Result<(), AssignmentError> {
    if costs.len() as u64 != expected {
        return Err(AssignmentError::CostCount {
            expected,
            costs: costs.len(),
        });
    }
    match costs.iter().position(|cost| !cost.is_valid()) {
        Some(position) => Err(AssignmentError::InvalidCost { position }),
        None => Ok(()),
    }
}

/// Refuses finite `costs` whose arithmetic could saturate, with `rows` nodes on the
/// smaller side.
///
/// With M the largest magnitude, an alternating path visits at most r rows, so its
/// raw cost, forward edges minus matched edges, is at most (2r − 1)M in magnitude.
/// Write D for −v.
///
/// Column reduction gives a column D = −c for its least cost c, so |D| ≤ M. A reduction
/// transfer raises one column's D by a slack of at most M plus the largest D, and
/// there are at most r of them, so D ≤ (2r + 1)M. Augmenting row reduction raises D but
/// never past (4r − 1)M, because of its floor. A search raises the D of each column it
/// scans and changes no other, so D ≥ −M at all times. A free column keeps its D, so
/// |D| ≤ M there. Since a search's first row has u = 0, a distance is the raw cost of
/// its path plus D. After a search, a scanned column has D equal to the raw cost of the
/// sink's path minus that of its own, plus the sink's D. That does not depend on its
/// earlier value, so −M ≤ D ≤ (4r − 1)M at all times. A re-solve keeps that true with M
/// the largest magnitude since the last solve from scratch, because a freed column gets
/// D = 0 and a stale D came from an earlier search or initialisation. That search's path
/// is a raw cost of its own instance, and the bound needs only that matched pairs are
/// tight, which a repair keeps.
///
/// A matched row has u = c + D, so −2M ≤ u ≤ 4rM, and every potential that the
/// initialisation or a repair gives a row has that form or is 0. Distances lie within
/// (6r − 2)M of 0, so `base.plus(cost)` is at most (10r − 1)M in magnitude and a stage
/// update at most (12r − 4)M. In augmenting row reduction, a reduced cost c + D lies
/// within 4rM of 0, a fall is at most (4r + 2)M, and the lowered potential before the
/// floor check at least −(8r + 1)M. The floor itself, (4r − 1)M, is built by doublings
/// that stay below 4rM. The total is at most rM.
///
/// Forced-pair costs search on the same potentials with every row matched. A detour
/// visits at most r rows, and a padding arc costs 0, so its raw cost is again at most
/// (2r − 1)M in magnitude. Its distance is a sum of reduced costs, so it is not
/// negative, and it is that raw cost minus the u of its first row, which the padding
/// lacks, plus the D of its last column, so it is at most 6rM. Every relaxed value and
/// the hub's distance are such distances, and `base.plus(cost)` lies within (6r + 3)M
/// of 0. In the forced cost, the detour minus u lies within (6r + 2)M of 0, then minus v
/// (10r + 1)M, plus the optimum (11r + 1)M, and plus the pair's cost (11r + 2)M. So all
/// values stay below 13rM, and so below 16rM.
fn confirm_range<C: Cost + Copy>(rows: u32, costs: impl Iterator<Item = C>) -> Result<(), AssignmentError> {
    if fits_range(rows, costs) {
        Ok(())
    } else {
        Err(AssignmentError::Overflow)
    }
}

/// Returns whether kM stays finite, for M the largest magnitude of the finite `costs`
/// and k the product of 16 and `count`, rounded up to a power of two. [`Cost`] has no
/// multiplication, so this doubles M.
pub(crate) fn fits_range<C: Cost + Copy>(count: u32, mut costs: impl Iterator<Item = C>) -> bool {
    let factor = (16 * u64::from(count.max(1))).next_power_of_two();
    if C::ZERO.components().is_some() {
        let limit = (i64::MAX as u64 - 1) / factor;
        return costs.all(|cost| crate::component_magnitude(cost) <= limit);
    }
    let mut limit = costs
        .map(magnitude)
        .fold(C::ZERO, |largest, cost| if cost > largest { cost } else { largest });
    let doublings = factor.ilog2();
    for _ in 0..doublings {
        limit = limit.plus(limit);
    }
    !limit.is_infinite()
}

/// Returns `cost` added to itself `count` times, by doubling and adding, or zero for
/// a count of zero. [`Cost`] has no multiplication, and the sum saturates.
pub(crate) fn times<C: Cost + Copy>(cost: C, count: u64) -> C {
    let (mut total, mut power) = (C::ZERO, cost);
    let mut remaining = count;
    while remaining > 0 {
        if remaining & 1 == 1 {
            total = total.plus(power);
        }
        remaining >>= 1;
        if remaining > 0 {
            power = power.plus(power);
        }
    }
    total
}

/// Returns the magnitude of a finite cost. With `i64` that is infinite for `i64::MIN`
/// and `-i64::MAX`, which have no finite magnitude.
pub(crate) fn magnitude<C: Cost + Copy>(cost: C) -> C {
    if cost < C::ZERO { C::ZERO.minus(cost) } else { cost }
}

/// The reason an assignment could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentError {
    /// The slice does not have the `expected` number of costs.
    CostCount { expected: u64, costs: usize },
    /// The cost at this position of the slice is NaN or negative infinity.
    InvalidCost { position: usize },
    /// The sides do not fit the graph.
    Sides(SidesError),
    /// Rows and columns together exceed the `u32` range of node ids.
    TooManyNodes { requested: u64 },
    /// Costs are too large for the arithmetic to stay clear of saturation, as the
    /// [module documentation](self#range) describes.
    Overflow,
}

impl From<SidesError> for AssignmentError {
    fn from(error: SidesError) -> Self {
        Self::Sides(error)
    }
}

impl Display for AssignmentError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CostCount { expected, costs } => write!(formatter, "expected {expected} costs but got {costs}"),
            Self::InvalidCost { position } => write!(formatter, "the cost at position {position} is invalid"),
            Self::Sides(error) => error.fmt(formatter),
            Self::TooManyNodes { requested } => write!(formatter, "{requested} nodes exceed the limit of node ids"),
            Self::Overflow => write!(
                formatter,
                "the costs are too large, so sums could overflow the cost type"
            ),
        }
    }
}

impl Error for AssignmentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sides(error) => Some(error),
            Self::CostCount { .. } | Self::InvalidCost { .. } | Self::TooManyNodes { .. } | Self::Overflow => None,
        }
    }
}
