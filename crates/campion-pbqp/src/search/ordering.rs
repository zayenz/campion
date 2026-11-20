//! The node orderings of exact search (D17): the stateless selection rules,
//! and dom/wdeg with last-conflict, which learns from the search's failures.
//!
//! [`WeightedDegree`] keeps its edge weights and last conflict in the search,
//! not in the [`SearchState`](super::SearchState): they are statistics, which
//! survive undo and never prune. The rules it follows are stated on
//! [`exact::Order::WeightedDegree`](crate::exact::Order::WeightedDegree).

use campion_core::Cost;

use crate::heuristic::selection::NodeSelection;
use crate::model::NodeId;
use crate::working::{EdgeGeneration, GraphEdge, Observer, WorkingGraph};

/// Picks the node that depth-first search branches on, and may learn from the
/// branches that fail.
pub(crate) trait NodeOrder {
    /// Returns the candidate to branch on, or `None` if there are no
    /// candidates. The choice never depends on the order of the candidates.
    fn select<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId>;

    /// Learns from `failure`, with `graph` still in the failed state that
    /// propagation left. Stateless orderings ignore it.
    fn record_failure<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, failure: Failure) {
        let _ = (graph, failure);
    }

    /// Forgets what it learned about edges that reductions created, keeping
    /// what it learned about setup edges. Created edges are told apart by
    /// generations local to one search's graph, so what it learned about
    /// them means nothing in another search, which deterministic parallel
    /// search needs when an ordering moves between threads. Stateless
    /// orderings learn nothing.
    fn forget_created_edges(&mut self) {}
}

/// A branching decision whose propagation failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failure {
    /// The node that the decision branched on.
    pub(crate) node: NodeId,
    /// The edge the failure is blamed on, if any.
    pub(crate) blamed: Option<GraphEdge>,
}

impl<S: NodeSelection> NodeOrder for S {
    fn select<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        NodeSelection::select(self, graph, candidates)
    }
}

/// dom/wdeg with last-conflict: the node of the last failed decision while it
/// is a candidate, and otherwise the candidate with the fewest live options
/// per unit of summed weight on its live edges.
#[derive(Debug, Clone, Default)]
pub(crate) struct WeightedDegree {
    weights: EdgeWeights,
    /// The node of the last failed decision, until a selection finds it is
    /// no longer a candidate.
    last_conflict: Option<NodeId>,
}

impl NodeOrder for WeightedDegree {
    fn select<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        candidates: impl Iterator<Item = NodeId>,
    ) -> Option<NodeId> {
        let candidates: Vec<NodeId> = candidates.collect();
        if let Some(node) = self.last_conflict {
            if candidates.contains(&node) {
                return Some(node);
            }
            self.last_conflict = None;
        }
        self.least_dom_over_wdeg(graph, candidates)
    }

    fn record_failure<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, failure: Failure) {
        if let Some(edge) = failure.blamed {
            self.weights.blame(graph, edge);
        }
        self.last_conflict = Some(failure.node);
    }

    fn forget_created_edges(&mut self) {
        self.weights.forget_created_edges();
    }
}

impl WeightedDegree {
    /// Returns the candidate with the smallest dom/wdeg, the lowest id on a
    /// tie, or `None` if there are no candidates.
    fn least_dom_over_wdeg<C: Cost, Obs: Observer<C>>(
        &self,
        graph: &WorkingGraph<'_, C, Obs>,
        mut candidates: Vec<NodeId>,
    ) -> Option<NodeId> {
        // Scanning in id order and keeping the first of equal ratios sends
        // ties to the lowest id (D18).
        candidates.sort_unstable();
        let mut best: Option<(NodeId, DomOverWdeg)> = None;
        for node in candidates {
            let ratio = DomOverWdeg {
                options: graph.domain(node).count() as u128,
                weight: self.weighted_degree(graph, node),
            };
            if best.as_ref().is_none_or(|(_, best_ratio)| ratio.is_below(best_ratio)) {
                best = Some((node, ratio));
            }
        }
        best.map(|(node, _)| node)
    }

    /// Returns the summed weight of the live edges at `node`.
    fn weighted_degree<C: Cost, Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>, node: NodeId) -> u128 {
        graph
            .adjacent(node)
            .iter()
            .map(|entry| u128::from(self.weights.weight(graph, entry.edge)))
            .sum()
    }
}

/// How [`WeightedDegree`] ranks a candidate: `options / weight`, where a
/// weight of zero, a node without live edges, ranks after every other.
#[derive(Debug, Clone, Copy)]
struct DomOverWdeg {
    options: u128,
    weight: u128,
}

impl DomOverWdeg {
    /// Returns whether this ratio is strictly below `other`. The products
    /// cannot overflow: both factors fit in 64 bits.
    fn is_below(&self, other: &Self) -> bool {
        match (self.weight, other.weight) {
            (0, _) => false,
            (_, 0) => true,
            _ => self.options * other.weight < other.options * self.weight,
        }
    }
}

/// The failures blamed on each edge, by edge index.
///
/// An index can hold several edges over a search, since undo releases the
/// edges that reductions created and a later reduction can create another at
/// the same index. Each entry belongs to the [`EdgeGeneration`] it was blamed
/// under, so an edge that reuses an index starts afresh, even when it equals
/// the released one. Setup edges keep [`EdgeGeneration::SETUP`] and so their
/// weights for the whole search.
#[derive(Debug, Clone, Default)]
struct EdgeWeights {
    entries: Vec<BlameEntry>,
}

/// The failures blamed on the edge of one generation at an index.
#[derive(Debug, Clone, Copy)]
struct BlameEntry {
    generation: EdgeGeneration,
    failures: u64,
}

impl Default for BlameEntry {
    /// No failure, blamed on no edge.
    fn default() -> Self {
        Self {
            generation: EdgeGeneration::SETUP,
            failures: 0,
        }
    }
}

impl EdgeWeights {
    /// Returns the weight of `edge`: one, plus the failures blamed on it in
    /// its current generation.
    fn weight<C: Cost, Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) -> u64 {
        let failures = self
            .entries
            .get(edge.index())
            .filter(|entry| entry.generation == graph.edge_generation(edge))
            .map_or(0, |entry| entry.failures);
        failures.saturating_add(1)
    }

    /// Blames one more failure on `edge`, forgetting those blamed on an
    /// earlier edge at its index.
    fn blame<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) {
        let index = edge.index();
        if self.entries.len() <= index {
            self.entries.resize(index + 1, BlameEntry::default());
        }
        let generation = graph.edge_generation(edge);
        let entry = &mut self.entries[index];
        if entry.generation != generation {
            *entry = BlameEntry {
                generation,
                failures: 0,
            };
        }
        entry.failures = entry.failures.saturating_add(1);
    }

    /// Forgets the failures blamed on created edges.
    fn forget_created_edges(&mut self) {
        for entry in &mut self.entries {
            if entry.generation != EdgeGeneration::SETUP {
                *entry = BlameEntry::default();
            }
        }
    }
}

#[cfg(test)]
mod tests;
