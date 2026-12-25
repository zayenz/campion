//! The oracles of matchings.

use campion_core::Cost;

use super::{BruteForceError, CompactEnds, MAX_EDGES};
use crate::spanning::{ForestError, Instance, checked_total};
use crate::{EdgeId, Graph};

/// Finds the size of a maximum matching of `graph`, which need not be bipartite,
/// by trying every set of disjoint edges. Self-loops are inert, so they never
/// count.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// assert_eq!(brute_force::maximum_matching_size(&triangle), Ok(1));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more
/// than [`MAX_EDGES`] candidates.
pub fn maximum_matching_size(graph: &Graph) -> Result<u32, BruteForceError> {
    let candidates: Vec<EdgeId> = (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| {
            let [first, second] = graph.ends(edge);
            first != second
        })
        .collect();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    Ok(largest_matching(&CompactEnds::new(graph, &candidates).ends, 0))
}

/// Returns the size of the largest matching among `ends` that avoids the nodes
/// set in `used`. At most [`MAX_EDGES`] edges touch at most 48 compact nodes, so
/// one bit per node fits, and the recursion is no deeper than the edges.
fn largest_matching(ends: &[[u32; 2]], used: u64) -> u32 {
    let Some((&[first, second], rest)) = ends.split_first() else {
        return 0;
    };
    let size_without_edge = largest_matching(rest, used);
    let edge_nodes = 1 << first | 1 << second;
    if used & edge_nodes != 0 {
        return size_without_edge;
    }
    size_without_edge.max(1 + largest_matching(rest, used | edge_nodes))
}

/// The best matching of an oracle's search, by the oracle's own measure.
#[derive(Debug, Clone, PartialEq)]
pub struct BestMatching<C> {
    /// The matched edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`.
    pub weight: C,
}

/// Finds a matching of greatest weight of `graph`, whatever its size, by trying every
/// set of disjoint candidate edges. Weights may be negative, so this can leave nodes
/// free that an edge could match. An infinite weight makes its edge absent, and
/// self-loops are inert.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
///
/// let matching = brute_force::maximum_weight_matching(&path, &[1_i64, 10, 1])?;
///
/// assert_eq!(matching.edges, [EdgeId::new(1)]);
/// assert_eq!(matching.weight, 10);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Of several heaviest matchings this returns one, always the same for the same input.
/// The weight is a plain sum, so with `f64` it can differ from a solver's by rounding.
///
/// Every candidate is summed before the search, which keeps each set's sum from
/// saturating, so this returns [`ForestError::Overflow`] if that sum overflows, even when
/// the matching's total would fit. It returns [`BruteForceError::TooManyEdges`] without
/// searching if there are more than [`MAX_EDGES`] candidates.
pub fn maximum_weight_matching<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
) -> Result<BestMatching<C>, BruteForceError> {
    best_matching(graph, weights, |with, without| with.weight > without.weight)
}

/// Finds a heaviest matching among the largest matchings of `graph`, as
/// [`maximum_weight_matching`] does, with the same limits.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
///
/// let matching = brute_force::maximum_cardinality_matching(&path, &[1_i64, 10, 1])?;
///
/// assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(matching.weight, 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_cardinality_matching<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
) -> Result<BestMatching<C>, BruteForceError> {
    best_matching(graph, weights, |with, without| {
        with.size > without.size || (with.size == without.size && with.weight > without.weight)
    })
}

/// Finds a perfect matching of least weight of `graph`, by trying every set of disjoint
/// candidate edges, with the limits of [`maximum_weight_matching`]. Returns `None` if no
/// such set covers every node.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let cycle = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
///
/// let matching = brute_force::minimum_perfect_matching(&cycle, &[1_i64, 3, 8, 4])?.unwrap();
///
/// assert_eq!(matching.edges, [EdgeId::new(1), EdgeId::new(3)]);
/// assert_eq!(matching.weight, 7);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_perfect_matching<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
) -> Result<Option<BestMatching<C>>, BruteForceError> {
    let best = best_matching(graph, weights, |with, without| {
        with.size > without.size || (with.size == without.size && with.weight < without.weight)
    })?;
    Ok((2 * best.edges.len() == graph.node_count() as usize).then_some(best))
}

/// Returns the matching of the candidate edges that `is_better` prefers.
fn best_matching<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
    is_better: fn(&PickedEdges<C>, &PickedEdges<C>) -> bool,
) -> Result<BestMatching<C>, BruteForceError> {
    let candidates = Instance::new(graph, weights)?.candidates();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    let costs: Vec<C> = candidates.iter().map(|edge| weights[edge.index()]).collect();
    // Checked in the order the search sums, because `f64` rounding depends on it.
    checked_total(costs.iter().rev().copied()).ok_or(ForestError::Overflow)?;

    let search = MatchingSearch {
        ends: &CompactEnds::new(graph, &candidates).ends,
        costs: &costs,
        is_better,
    };
    let best = search.best_from(0, 0);
    let is_picked = |position: &usize| best.positions >> position & 1 == 1;
    Ok(BestMatching {
        edges: (0..candidates.len())
            .filter(is_picked)
            .map(|position| candidates[position])
            .collect(),
        weight: best.weight,
    })
}

/// The search of [`best_matching`], over edges parallel to their costs.
struct MatchingSearch<'a, C> {
    ends: &'a [[u32; 2]],
    costs: &'a [C],
    is_better: fn(&PickedEdges<C>, &PickedEdges<C>) -> bool,
}

/// Some disjoint edges, with a bit per position.
struct PickedEdges<C> {
    positions: u32,
    size: u32,
    weight: C,
}

impl<C: Cost + Copy> MatchingSearch<'_, C> {
    /// Returns the best matching of the edges from `position` on that avoids the nodes
    /// set in `used`. At most [`MAX_EDGES`] edges touch at most 48 compact nodes, so one
    /// bit per node and per position fits, and the recursion is no deeper than the edges.
    fn best_from(&self, position: usize, used: u64) -> PickedEdges<C> {
        let Some(&[first, second]) = self.ends.get(position) else {
            return PickedEdges {
                positions: 0,
                size: 0,
                weight: C::ZERO,
            };
        };
        let without = self.best_from(position + 1, used);
        let edge_nodes = 1 << first | 1 << second;
        if used & edge_nodes != 0 {
            return without;
        }
        let rest = self.best_from(position + 1, used | edge_nodes);
        let with = PickedEdges {
            positions: rest.positions | 1 << position,
            size: rest.size + 1,
            weight: rest.weight.plus(self.costs[position]),
        };
        if (self.is_better)(&with, &without) {
            with
        } else {
            without
        }
    }
}
