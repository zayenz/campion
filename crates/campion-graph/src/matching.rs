//! Maximum matchings.
//!
//! A matching is a set of edges of which no two share a node. A maximum matching
//! has as many edges as any matching of the graph. Two solvers find one, and two more
//! weigh the edges. A perfect matching covers every node.
//!
//! [`maximum_matching`] takes any graph, and [`GeneralMatchingWorkspace`] is the same
//! solve for a caller that repeats it, because the workspace keeps its buffers between
//! calls. [`GeneralMatchingWorkspace::maximum_from`] starts from a partial matching.
//!
//! [`maximum_bipartite_matching`] has the better time bound on a bipartite graph, and a
//! [`Sides`] argument names its two sides. [`two_colour`](crate::two_colour) derives them, and a
//! disconnected graph may split in any way that fits. [`MatchingWorkspace`] is its
//! repeatable form.
//!
//! A [`View`] hides nodes and edges from a bipartite solve without changing the graph,
//! and [`MatchingWorkspace::repair`] restores a maximum matching after a view hides more,
//! by augmenting from the previous matching. This is what a propagator wants of an
//! alldifferent constraint, whose graph stays fixed while its domains shrink.
//!
//! [`maximum_weight_matching`] finds a matching of greatest weight, and
//! [`maximum_cardinality_matching`] a heaviest matching among the largest, on any graph.
//! [`WeightedMatchingWorkspace`] is their repeatable form. [The weighted
//! blossom](#the-weighted-blossom) describes them. [`minimum_weight_perfect_matching`]
//! finds a [perfect matching](#minimum-weight-perfect-matching) of least weight, or
//! reports that none exists.
//!
//! - A self-loop is inert. It is never matched, and it needs no covering.
//! - Parallel edges stay distinct, and a matching uses at most one of them. A mate
//!   is an [`ArcId`] rather than a node, so it says which one.
//! - Isolated nodes stay free.
//!
//! The result is a function of the input, so a repeated call returns the same
//! edges. Edge ids follow input order, so permuting the input can change which of
//! several maximum matchings comes back. Only the size stays the same, and the barrier
//! of a [`GeneralMatching`], which depends on the graph alone.
//!
//! # The algorithms
//!
//! Both unweighted solvers begin with a two-sided minimum-degree greedy start, which
//! matches most nodes. It is exact on forests, because it picks leaves first.
//!
//! On a bipartite graph, Hopcroft-Karp then finds, in each phase,
//! a maximal set of disjoint shortest augmenting paths, and the Duff-Wiberg pass
//! adds further disjoint paths from the free right nodes that remain. This takes
//! O(√n m) time for n nodes and m edges, and no step recurses.
//!
//! - J. E. Hopcroft and R. M. Karp, An n^5/2 algorithm for maximum matchings in
//!   bipartite graphs, SIAM Journal on Computing 2(4), 1973.
//! - I. S. Duff and T. Wiberg, Remarks on implementation of O(n^1/2 τ) assignment
//!   algorithms, ACM Transactions on Mathematical Software 14(3), 1988.
//! - I. S. Duff, K. Kaya and B. Uçar, Design, implementation, and analysis of
//!   maximum transversal algorithms, ACM Transactions on Mathematical Software
//!   38(2), 2011. Section 3.3.2 gives the phases, and section 4.3 the start.
//!
//! On a general graph, Edmonds' algorithm grows an alternating tree from each free
//! node in turn. An odd cycle in a tree is a blossom. A union-find over nodes records
//! each blossom with its base, so blossoms are never contracted in the graph, and
//! Gabow's labels recover the augmenting path through any nesting. Trees grow depth
//! first, which makes one end of a closing edge an ancestor of the other, and a node
//! first looks for a free neighbour, the stopping test of Kececioglu and Pecqueur. A
//! tree that finds no path keeps its labels, because no later search can use its nodes.
//! This takes O(nm α) time, where α is the inverse Ackermann function, and no step
//! recurses, however deep the nesting.
//!
//! - J. Edmonds, Paths, trees, and flowers, Canadian Journal of Mathematics 17, 1965.
//! - H. N. Gabow, An efficient implementation of Edmonds' algorithm for maximum
//!   matching on graphs, Journal of the ACM 23(2), 1976.
//! - R. E. Tarjan, Data Structures and Network Algorithms, SIAM, 1983, chapter 9.
//! - J. D. Kececioglu and J. Pecqueur, Computing maximum-cardinality matchings in
//!   sparse general graphs, Workshop on Algorithm Engineering, 1998.
//!
//! # Checking
//!
//! [`Instance`] checks results without [`Sides`] or any solver.
//! Its [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms
//! that a claim is a matching of the claimed size, and it does **not** prove the
//! matching maximum, unlike the checker of [`spanning`](crate::spanning).
//! [`Instance::check_cover`] does prove that, given the König cover of a result, and
//! [`Instance::check_barrier`] given the Gallai-Edmonds set of a [`GeneralMatching`],
//! through the Tutte-Berge formula. [`Instance::check_hall_set`] proves that no matching
//! covers a set of nodes, which [`MatchingWorkspace::hall_set`] returns for a node that a
//! bipartite matching leaves free. [`Instance::in_view`] checks a result against a
//! [`View`].
//!
//! # Checking weighted matchings
//!
//! [`WeightedInstance`] checks a matching of greatest weight, and it comes before any
//! solver, so that a solver is tested against something it did not write. An infinite
//! weight makes its edge absent, and a self-loop stays inert. Its
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms that a
//! claim is a matching of the claimed weight, and it does **not** prove the matching
//! optimal. [`WeightedInstance::check_maximum_weight`],
//! [`WeightedInstance::check_maximum_cardinality`] and
//! [`WeightedInstance::check_minimum_perfect`] do prove that on `i64`, given [`Duals`],
//! and on `f64` only as the last paragraph here says.
//!
//! Write u for the dual of a node, which [`Duals`] stores doubled, and z for the dual of
//! a blossom, an odd set of nodes. Blossoms must be laminar: two are disjoint, or one lies
//! strictly inside the other. Write f for the dual that a free node must carry. The
//! first two checks require:
//!
//! 1. z ≥ 0 on every blossom.
//! 2. u(a) + u(b) + the z of the blossoms that hold both a and b ≥ w on every edge of
//!    weight w between nodes a and b, parallel edges included, with equality on every
//!    matched edge.
//! 3. f ≤ 0, f ≤ u on every node, and u = f on every free node.
//! 4. A blossom B with z > 0 holds (|B| - 1) / 2 matched edges, which is as many as any
//!    matching can have inside an odd set.
//!
//! Take any matching N of the graph, with n nodes in all, and write D for Σu + Σz(|B| - 1) / 2.
//! Conditions 1 and 2 bound w(N) by the u of the nodes it covers plus Σz(|B| - 1) / 2, and
//! the nodes that it leaves free each have u ≥ f, so w(N) ≤ D - f(n - 2|N|). The claimed
//! matching M reaches that bound, by conditions 2, 3 and 4, so
//! w(M) - w(N) ≥ 2f(|M| - |N|). As f ≤ 0, M is at least as heavy as every matching at
//! least as large.
//!
//! The two modes choose f, and each closes the argument in its own way:
//!
//! - **Maximum weight.** Every u must be non-negative and f is zero, so the difference
//!   above is at least zero whatever the size of N. M is a matching of greatest weight.
//! - **Maximum cardinality.** Node duals may be negative, and f is the smaller of zero and
//!   the lowest u, the rule of van Rantwijk's `verifyOptimum`. That rule does **not**
//!   prove M maximum in size. On the path 0-1-2-3 with weights 1, 10 and 1, the matching
//!   of its middle edge passes with doubled node duals 0, 10, 10 and 0, though the two
//!   outer edges match every node. So this check also takes a barrier, which
//!   [`Instance::check_barrier`] tests against the finite edges. Then no matching is
//!   larger than M, and M is a heaviest matching among the largest. The Gallai-Edmonds set
//!   of a [`GeneralMatching`] of those edges serves as the barrier.
//!
//! [`WeightedInstance::check_minimum_perfect`] applies conditions 1, 2 and 4 to the negated
//! weights, so w below means the negated weight of an edge, and it requires M to cover
//! every node. Condition 3 has nothing to say, and u may have any sign. Every perfect
//! matching N covers every node, so conditions 1 and 2 bound the sum of its w by D, and M
//! reaches D by conditions 2 and 4. So M is a heaviest perfect matching of the negated
//! weights, which is a lightest of the weights themselves.
//!
//! [`WeightedInstance::check_no_perfect_matching`] takes a barrier alone, and passes if the
//! Tutte-Berge bound of [`Instance::check_barrier`] falls short of covering the nodes of
//! the finite edges. It never adds a weight, so it is a proof on `f64` as well.
//!
//! Each check of duals takes O(nb + md) time, for m edges and b blossoms nested d deep. A dual sum
//! that would saturate is a [`Violation::SlackRange`], and never passes.
//!
//! The checks of duals are exact on `i64`. With `f64` they round too, so they are advisory:
//! they can refuse a good result, and they can accept a bad one, because duals of 2¹⁰⁰ can
//! hide a weight in the rounding. They are a proof only when the weights, the duals and
//! their sums are integers below 2⁵³.
//!
//! # The weighted blossom
//!
//! [`maximum_weight_matching`] returns a matching of greatest weight, of any size, and
//! [`maximum_cardinality_matching`] a heaviest matching among those with the most edges.
//! On the path 0-1-2-3 with weights 1, 10 and 1, the first takes the middle edge, of weight
//! 10, and the second the two outer edges, of weight 2. These claims hold exactly on
//! `i64`, and on `f64` as [its section](#f64) says.
//!
//! - Weights may be negative or zero.
//! - An infinite weight makes its edge absent, so it is never matched and counts for
//!   nothing in the size of a matching.
//! - A self-loop is inert, whatever its weight.
//! - Parallel edges stay distinct, and a mate says which of them was matched.
//! - A weight list of the wrong length, a NaN or a weight of negative infinity gives a
//!   [`WeightError`], as [`WeightedInstance::new`] does, and so do weights out of
//!   [range](#range).
//! - A graph of 2³¹ nodes or more panics, because a blossom needs an id in a `u32`.
//!
//! Both are the primal-dual method in the form of Galil's survey. A stage grows
//! alternating trees from every free node at once. When no tight edge remains to follow,
//! it moves the duals by the largest step they allow, which makes an edge tight, empties a
//! blossom's dual or ends the search. A tight edge may label a node, close a blossom or
//! join two trees, and the last of these augments the matching and ends the stage. A stage
//! that finds no augmenting path is the last. This takes O(n(n² + m)) time for n nodes and
//! m edges, so O(n³) on a simple graph, and O(n + m) memory. No step recurses, however deep
//! blossoms nest.
//!
//! Each result carries [`Duals`] for the [checks](#checking-weighted-matchings) above. To
//! add a barrier, [`maximum_cardinality_matching`] runs Edmonds' algorithm over the finite
//! edges from the matching it found, which is one failed search per tree.
//!
//! As with the other solvers, a repeated call returns the same edges, and permuting the
//! input can change which of several optima comes back. On `i64` the weight stays the same.
//!
//! - J. Edmonds, Maximum matching and a polyhedron with 0,1-vertices, Journal of Research
//!   of the National Bureau of Standards 69B, 1965.
//! - Z. Galil, Efficient algorithms for finding maximum matching in graphs, ACM Computing
//!   Surveys 18(1), 1986.
//!
//! # Minimum weight perfect matching
//!
//! [`minimum_weight_perfect_matching`] returns a perfect matching of least weight, as a
//! [`PerfectMatchingOutcome::Optimal`]. On the four-cycle 0-1-2-3 with weights 1, 3, 8 and
//! 4 in order around it, it takes the second and fourth edges, of weight 7, and maximum
//! cardinality the other two, of weight 9. This claim holds exactly on `i64`, and on `f64`
//! as [its section](#f64) says.
//!
//! - A perfect matching covers every node, so a node with only self-loops or absent edges
//!   rules one out. The empty graph has one, of no edges.
//! - An infinite weight makes its edge absent, as it does in the other modes.
//! - Negative weights need no shift.
//!
//! It runs Edmonds' algorithm over the finite edges first. If that matching is not perfect,
//! no perfect matching exists, and the outcome is
//! [`PerfectMatchingOutcome::Infeasible`], with the Gallai-Edmonds set as its witness, for
//! [`WeightedInstance::check_no_perfect_matching`]. This is an outcome and not an error,
//! because it answers the question and comes with a proof. It takes O(nm α) time, and the
//! weights play no part in it beyond the checks on entry.
//!
//! Otherwise it negates the weights and runs [`maximum_cardinality_matching`]. A largest
//! matching is then perfect, so a heaviest among the largest is a lightest perfect matching
//! of the weights. This adds no constant to the weights, so it needs no more
//! [range](#range) than the other modes. Its `weight` is the total of the original weights,
//! and its [`Duals`] are duals of the negated weights.
//!
//! # Attribution
//!
//! The core of the weighted blossom was written from a description of the method, in the
//! terms of Edmonds and Galil, by an author who had seen no other implementation of it.
//! That description was drawn up from an earlier core, a port of `mwmatching.py` by Joris
//! van Rantwijk, which has been removed. The hard test cases come from NetworkX, under its
//! BSD licence. No code or text here comes from Blossom V.
//!
//! # Range
//!
//! The weighted solvers require [`HalvableCost`], implemented for `i64` and
//! `f64`. Lexicographic weights cannot enter the blossom search.
//!
//! All three weighted solvers refuse weights that could reach the end of the cost range,
//! with [`WeightError::Overflow`]. Write W for the largest magnitude of a usable weight, which
//! is one on an edge that is neither infinite nor a self-loop, and k for 16n rounded up to
//! a power of two. Then kW must be finite. On `i64`, W stays below 2⁵⁸ on two nodes, 2⁵⁰ on
//! 512 and 2⁴⁹ on 1000, and `i64::MIN` and `-i64::MAX` are always refused, as their
//! magnitude is infinite. A solve within this range cannot saturate, and neither can the
//! checks of its result. [`WeightedInstance::new`] applies no such limit, because a check
//! of a claim needs none.
//!
//! [`minimum_weight_perfect_matching`] applies this rule to the weights it was given,
//! before it negates them, and the rule is the same for a weight and its negation. Negating
//! `-i64::MAX` would otherwise give the infinite weight of an absent edge, and the edge
//! would silently go.
//!
//! The factor of n is real. In maximum cardinality mode, a path of alternating edges of
//! -W and W drives node duals far past W, and they grow with the length of the path. In
//! maximum weight mode the duals stay within a few W, but the total of a matching still
//! reaches nW / 2, so one rule serves both.
//!
//! # `f64`
//!
//! A solve on `f64` rounds. It still returns a valid matching and it always ends, because
//! a stage treats the edge that a step of the duals chose as tight, whatever rounding left
//! of its slack. The matching can fall short of the optimum, in weight or in size, by what
//! rounding hides, and a permuted input can change the weight by as much. Integer weights
//! are exact while kW stays below 2⁵³, because every value in the solve is then an integer
//! that `f64` holds. Otherwise the checks stay advisory, as
//! [their section](#checking-weighted-matchings) says.
//!
//! [`minimum_weight_perfect_matching`] decides whether a perfect matching exists by counting
//! alone, so its outcome is exact on `f64`, and a result of `Optimal` is always perfect. The
//! weight of that matching can fall short of the optimum in the same way. Where rounding
//! left the solve short of perfect, Edmonds' algorithm completes it. Its duals then need
//! not certify the matching returned, and the rounded check may accept or refuse them.

use campion_core::{Cost, HalvableCost};

use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError, View};

mod check;
mod edmonds;
mod hopcroft_karp;
mod minimum_degree;
mod weighted_blossom;
mod weighted_check;

pub use check::{Instance, Violation};
pub use edmonds::GeneralMatchingWorkspace;
pub use hopcroft_karp::{HallSetError, MatchingWorkspace};
pub use weighted_blossom::WeightedMatchingWorkspace;
use weighted_blossom::confirm_input;
pub use weighted_check::{Blossom, Duals, FlatDuals, WeightError, WeightedInstance};

/// A maximum matching of a bipartite graph, with its proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BipartiteMatching {
    /// Per node, the arc leaving it along its matched edge, or `None` if it is
    /// free.
    pub mates: Vec<Option<ArcId>>,
    /// The matched edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// A König cover, in ascending id order: as many nodes as `edges`, with an
    /// end of every edge of the graph among them. Each matched edge needs a cover
    /// node of its own, so such a cover proves that no matching is larger.
    pub cover: Vec<NodeId>,
}

/// A maximum matching of a general graph, with its proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralMatching {
    /// Per node, the arc leaving it along its matched edge, or `None` if it is
    /// free.
    pub mates: Vec<Option<ArcId>>,
    /// The matched edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The Gallai-Edmonds set A, in ascending id order: the nodes outside the set D of
    /// nodes that some maximum matching leaves free, with a neighbour in D.
    /// [`Instance::check_barrier`] proves the matching maximum with it. A depends only
    /// on the graph, never on which maximum matching came back.
    pub barrier: Vec<NodeId>,
}

/// The matching of a weighted solve, with its duals, as the
/// [module documentation](self#the-weighted-blossom) describes. It has the greatest weight
/// from [`maximum_weight_matching`], is a heaviest among the largest inside a
/// [`LargestWeightedMatching`], and a lightest perfect matching inside a
/// [`PerfectMatchingOutcome`].
#[derive(Debug, Clone, PartialEq)]
pub struct WeightedMatching<C> {
    /// Per node, the arc leaving it along its matched edge, or `None` if it is free.
    pub mates: Vec<Option<ArcId>>,
    /// The matched edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`, summed in ascending id order.
    pub weight: C,
    /// The certificate that the checks of [`WeightedInstance`] take, for the mode of the
    /// solve. It proves the matching optimal on `i64`, and on `f64` only as the
    /// [module documentation](self#f64) says. In maximum cardinality mode that takes the
    /// barrier of the [`LargestWeightedMatching`] as well. In a
    /// [`PerfectMatchingOutcome`] these are duals of the negated weights.
    pub duals: Duals<C>,
}

/// A heaviest matching among the largest, with its proof, as the
/// [module documentation](self#the-weighted-blossom) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct LargestWeightedMatching<C> {
    pub matching: WeightedMatching<C>,
    /// The Gallai-Edmonds set A of the finite edges, in ascending id order, which proves
    /// that no matching of those edges is larger.
    pub barrier: Vec<NodeId>,
}

/// The result of [`minimum_weight_perfect_matching`].
#[derive(Debug, Clone, PartialEq)]
pub enum PerfectMatchingOutcome<C> {
    /// A perfect matching of least weight, within rounding on `f64`.
    Optimal(WeightedMatching<C>),
    /// No perfect matching exists. `barrier` holds the Gallai-Edmonds set A of the finite
    /// edges, in ascending id order, which
    /// [`WeightedInstance::check_no_perfect_matching`] takes as proof.
    Infeasible { barrier: Vec<NodeId> },
}

/// Finds a maximum matching of `graph`, as the [module documentation](self)
/// describes. `sides` must fit `graph`, and [`SidesError`] says how it does not.
///
/// ```
/// use campion_graph::matching::maximum_bipartite_matching;
/// use campion_graph::{EdgeId, Graph, NodeId, Sides};
///
/// // Both left nodes want right node 2, and only node 1 has another choice.
/// let graph = Graph::from_edges(4, &[0, 1, 1], &[2, 2, 3])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
///
/// let matching = maximum_bipartite_matching(&graph, &sides)?;
///
/// assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(matching.cover.len(), 2);
/// assert_eq!(graph.head(matching.mates[1].unwrap()), NodeId::new(3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_bipartite_matching(graph: &Graph, sides: &Sides) -> Result<BipartiteMatching, SidesError> {
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(graph, sides)?;
    Ok(workspace.into_matching())
}

/// Finds a maximum matching of `graph`, which may be any graph, as the
/// [module documentation](self) describes.
///
/// ```
/// use campion_graph::matching::{Instance, maximum_matching};
/// use campion_graph::{EdgeId, Graph, NodeId};
///
/// // A triangle with a pendant node: only the edges 0-1 and 2-3 match every node.
/// let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
///
/// let matching = maximum_matching(&graph);
///
/// assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(3)]);
/// assert!(matching.barrier.is_empty());
/// assert_eq!(graph.head(matching.mates[3].unwrap()), NodeId::new(2));
/// assert_eq!(Instance::new(&graph).check_barrier(&matching.edges, &matching.barrier), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_matching(graph: &Graph) -> GeneralMatching {
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum(graph);
    workspace.into_matching()
}

/// Finds a matching of greatest weight of `graph`, of any size, as the
/// [module documentation](self#the-weighted-blossom) describes. Weights may be negative,
/// and an infinite weight makes its edge absent. On `f64` the result is a valid matching
/// that can fall short by rounding, as [that documentation](self#f64) says.
///
/// ```
/// use campion_graph::matching::{WeightedInstance, maximum_weight_matching};
/// use campion_graph::{EdgeId, Graph};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
/// let weights = [1, 10, 1];
///
/// let matching = maximum_weight_matching(&path, &weights)?;
///
/// assert_eq!(matching.edges, [EdgeId::new(1)]);
/// assert_eq!(matching.weight, 10);
///
/// let instance = WeightedInstance::new(&path, &weights)?;
/// assert_eq!(instance.check_maximum_weight(&matching.edges, &matching.duals), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_weight_matching<C: HalvableCost>(
    graph: &Graph,
    weights: &[C],
) -> Result<WeightedMatching<C>, WeightError> {
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_weight(graph, weights)?;
    Ok(workspace.into_matching())
}

/// Finds a heaviest matching among the largest of `graph`, as the
/// [module documentation](self#the-weighted-blossom) describes. An infinite weight makes
/// its edge absent, so size counts finite edges alone. On `f64` the result is a valid
/// matching that can fall short by rounding, as [that documentation](self#f64) says.
///
/// ```
/// use campion_graph::matching::{WeightedInstance, maximum_cardinality_matching};
/// use campion_graph::{EdgeId, Graph};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
/// let weights = [1, 10, 1];
///
/// let largest = maximum_cardinality_matching(&path, &weights)?;
/// let matching = &largest.matching;
///
/// assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(matching.weight, 2);
///
/// let instance = WeightedInstance::new(&path, &weights)?;
/// assert_eq!(
///     instance.check_maximum_cardinality(&matching.edges, &matching.duals, &largest.barrier),
///     Ok(())
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_cardinality_matching<C: HalvableCost>(
    graph: &Graph,
    weights: &[C],
) -> Result<LargestWeightedMatching<C>, WeightError> {
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(graph, weights)?;
    Ok(workspace.into_largest())
}

/// Finds a perfect matching of least weight of `graph`, or proves that none exists, as the
/// [module documentation](self#minimum-weight-perfect-matching) describes. On `f64` a
/// perfect matching can fall short of the least weight by rounding, as
/// [that documentation](self#f64) says.
///
/// ```
/// use campion_graph::matching::{PerfectMatchingOutcome, WeightedInstance, minimum_weight_perfect_matching};
/// use campion_graph::{EdgeId, Graph, NodeId};
///
/// let cycle = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// let weights = [1, 3, 8, 4];
/// let instance = WeightedInstance::new(&cycle, &weights)?;
///
/// let PerfectMatchingOutcome::Optimal(matching) = minimum_weight_perfect_matching(&cycle, &weights)? else {
///     panic!("the cycle has a perfect matching");
/// };
/// assert_eq!(matching.edges, [EdgeId::new(1), EdgeId::new(3)]);
/// assert_eq!(matching.weight, 7);
/// assert_eq!(instance.check_minimum_perfect(&matching.edges, &matching.duals), Ok(()));
///
/// // Node 1 is the only neighbour of nodes 0 and 2 here.
/// let star = Graph::from_edges(4, &[1, 1, 1], &[0, 2, 3])?;
/// let weights = [1, 1, 1];
/// let instance = WeightedInstance::new(&star, &weights)?;
///
/// let outcome = minimum_weight_perfect_matching(&star, &weights)?;
/// let barrier = vec![NodeId::new(1)];
/// assert_eq!(instance.check_no_perfect_matching(&barrier), Ok(()));
/// assert_eq!(outcome, PerfectMatchingOutcome::Infeasible { barrier });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_weight_perfect_matching<C: HalvableCost>(
    graph: &Graph,
    weights: &[C],
) -> Result<PerfectMatchingOutcome<C>, WeightError> {
    // This reads the weights as given, because negation can saturate into infinity.
    let finite_edges = confirm_input(graph, weights)?.finite_edges();
    let view = View {
        nodes: None,
        edges: Some(&finite_edges),
    };
    let mut largest = GeneralMatchingWorkspace::new();
    largest.maximum_in(graph, view);
    if 2 * largest.edges().len() < graph.node_count() as usize {
        let barrier = largest.into_matching().barrier;
        return Ok(PerfectMatchingOutcome::Infeasible { barrier });
    }

    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(graph, &negated(weights))?;
    Ok(PerfectMatchingOutcome::Optimal(workspace.into_perfect(weights)))
}

/// Negates the finite `weights`. An infinite weight stays, so its edge stays absent.
fn negated<C: Cost + Copy>(weights: &[C]) -> Vec<C> {
    let negate = |&weight: &C| {
        if weight.is_infinite() {
            weight
        } else {
            C::ZERO.minus(weight)
        }
    };
    weights.iter().map(negate).collect()
}

/// Returns whether `arc`, which leaves the visible node `tail`, could be matched in
/// `view`. A self-loop never is.
pub(crate) fn is_matchable(graph: &Graph, view: View<'_>, tail: NodeId, arc: ArcId) -> bool {
    let head = graph.head(arc);
    head != tail && view.shows_edge(arc.edge(), [tail, head])
}
