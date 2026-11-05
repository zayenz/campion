//! Maximum matchings.
//!
//! A matching is a set of edges of which no two share a node. A maximum matching
//! has as many edges as any matching of the graph. There are two solvers.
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
//! Both solvers begin with a two-sided minimum-degree greedy start, which matches most
//! nodes. It is exact on forests, because it picks leaves first.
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
//! through the Tutte-Berge formula. [`Instance::in_view`] checks a result against a
//! [`View`].
//!
//! # Checking weighted matchings
//!
//! [`WeightedInstance`] checks a matching of greatest weight, and it comes before any
//! solver, so that a solver is tested against something it did not write. An infinite
//! weight makes its edge absent, and a self-loop stays inert. Its
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms that a
//! claim is a matching of the claimed weight, and it does **not** prove the matching
//! optimal. [`WeightedInstance::check_maximum_weight`] and
//! [`WeightedInstance::check_maximum_cardinality`] do prove that on `i64`, given
//! [`Duals`], and on `f64` only as the last paragraph here says.
//!
//! Write u for the dual of a node, which [`Duals`] stores doubled, and z for the dual of
//! a blossom, an odd set of nodes. Blossoms must be laminar: two are disjoint, or one lies
//! strictly inside the other. Write f for the dual that a free node must carry. Both
//! checks require:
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
//! Each check takes O(nb + md) time, for m edges and b blossoms nested d deep. A dual sum
//! that would saturate is a [`Violation::SlackRange`], and never passes.
//!
//! These checks are exact on `i64`. With `f64` they round too, so they are advisory:
//! they can refuse a good result, and they can accept a bad one, because duals of 2¹⁰⁰ can
//! hide a weight in the rounding. They are a proof only when the weights, the duals and
//! their sums are integers below 2⁵³.

use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError, View};

mod check;
mod edmonds;
mod hopcroft_karp;
mod minimum_degree;
mod weighted_check;

pub use check::{Instance, Violation};
pub use edmonds::GeneralMatchingWorkspace;
pub use hopcroft_karp::MatchingWorkspace;
pub use weighted_check::{Blossom, Duals, WeightError, WeightedInstance};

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

/// Returns whether `arc`, which leaves the visible node `tail`, could be matched in
/// `view`. A self-loop never is.
fn is_matchable(graph: &Graph, view: View<'_>, tail: NodeId, arc: ArcId) -> bool {
    let head = graph.head(arc);
    head != tail && view.shows_edge(arc.edge(), [tail, head])
}
