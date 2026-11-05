//! Maximum matchings.
//!
//! A matching is a set of edges of which no two share a node. A maximum matching
//! has as many edges as any matching of the graph. The graph here is bipartite, so
//! a [`Sides`] argument names its two sides. [`two_colour`](crate::two_colour)
//! derives them, and a disconnected graph may split in any way that fits.
//!
//! [`maximum_bipartite_matching`] is the one-line form, and [`MatchingWorkspace`]
//! is the same solve for a caller that repeats it, because the workspace keeps its
//! buffers between calls.
//!
//! A [`View`] hides nodes and edges from a solve without changing the graph, and
//! [`MatchingWorkspace::repair`] restores a maximum matching after a view hides more,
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
//! several maximum matchings comes back, and only the size stays the same.
//!
//! # The algorithm
//!
//! A two-sided minimum-degree greedy start matches most nodes. It is exact on
//! forests, because it picks leaves first. Hopcroft-Karp then finds, in each phase,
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
//! # Checking
//!
//! [`Instance`] checks results without [`Sides`] or any solver.
//! Its [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms
//! that a claim is a matching of the claimed size, and it does **not** prove the
//! matching maximum, unlike the checker of [`spanning`](crate::spanning).
//! [`Instance::check_cover`] does prove that, given the König cover of a result.
//! [`Instance::in_view`] checks a result against a [`View`].

use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError, View};

mod check;
mod hopcroft_karp;
mod minimum_degree;

pub use check::{Instance, Violation};
pub use hopcroft_karp::MatchingWorkspace;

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

/// Returns whether `arc`, which leaves the visible node `tail`, could be matched in
/// `view`. A self-loop never is.
fn is_matchable(graph: &Graph, view: View<'_>, tail: NodeId, arc: ArcId) -> bool {
    let head = graph.head(arc);
    head != tail && view.shows_edge(arc.edge(), [tail, head])
}
