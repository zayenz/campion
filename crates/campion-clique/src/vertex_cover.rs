//! An exact minimum vertex cover solver. The nodes outside a maximum independent set are
//! a minimum vertex cover, so it runs [`independent_set::solve`] and returns the other
//! nodes.
//!
//! ```
//! use campion_clique::vertex_cover::solve;
//! use campion_clique::{Instance, Problem};
//! use campion_core::{Limits, Outcome, SolutionChecker};
//! use campion_graph::{Graph, NodeId};
//!
//! // A cycle 0 to 4.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let report = solve(&graph, Limits::default())?;
//!
//! let Outcome::Optimal { solution: cover, .. } = report.outcome else { unreachable!() };
//! assert_eq!(cover.cost(), 3);
//! assert_eq!(Instance::new(&graph, Problem::MinVertexCover).check(&cover), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`bound`] returns a lower bound on the size of a vertex cover without a search, the
//! bound that a stopped solve reports.

use campion_core::{Bound, Limits};
use campion_graph::{Graph, NodeId};

use crate::clique_cover::DoubleCliqueCover;
use crate::independent_set::{self, ComponentTooLarge, Found, SetReport};

/// Finds a minimum vertex cover of `graph`, whose self-loops and parallel edges are
/// inert.
///
/// The solution's nodes are in ascending order and its cost is their number. The status,
/// the statistics, the [limits](independent_set#limits) and the errors are those of
/// [`independent_set::solve`]: a stopped solve is feasible with the nodes outside the
/// independent set found so far. Its bound is the lower bound on the size of a vertex
/// cover that the same witness proves: the number of nodes less the upper bound on an
/// independent set.
pub fn solve(graph: &Graph, limits: Limits) -> Result<SetReport, ComponentTooLarge> {
    Ok(cover_report(graph, independent_set::find(graph, limits)?))
}

/// Returns the report of the vertex cover of `graph` that the independent set `found`
/// leaves: the nodes outside the set, with the bound on a cover that its witness proves.
pub(crate) fn cover_report(graph: &Graph, found: Found) -> SetReport {
    let mut is_independent = vec![false; graph.node_count() as usize];
    for node in &found.set {
        is_independent[node.index()] = true;
    }
    let cover = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|node| !is_independent[node.index()])
        .collect();
    let bound = found.bound.map(|bound| cover_bound(graph, bound));
    independent_set::report(cover, bound, found.statistics)
}

/// Returns a lower bound on the size of a vertex cover of `graph` without searching: the
/// number of nodes less the upper bound of [`independent_set::bound`] on an independent
/// set, with the same [`DoubleCliqueCover`] as the witness. It costs what that bound costs.
pub fn bound(graph: &Graph) -> Bound<i64, DoubleCliqueCover> {
    cover_bound(graph, independent_set::bound(graph))
}

/// Turns an upper bound on the size of an independent set of `graph` into the lower bound
/// on the size of a vertex cover that the same witness proves.
fn cover_bound(graph: &Graph, independence: Bound<i64, DoubleCliqueCover>) -> Bound<i64, DoubleCliqueCover> {
    Bound {
        value: i64::from(graph.node_count()) - independence.value,
        witness: independence.witness,
    }
}
