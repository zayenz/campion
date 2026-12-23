//! The seeded queries a network is timed on, and their answers, checked against the
//! library's Dijkstra solve before anything is timed.

use campion_graph::generators::fill_weights;
use campion_graph::{Digraph, NodeId};

use crate::dijkstra_to_target::DijkstraToTarget;
use crate::router::Router;

/// How many sources, each with one local and one long pair.
const SOURCES: usize = 1000;
/// A local pair's target is among the first this many nodes the source's search settles.
pub const LOCAL_RANK: usize = 300;
/// How many targets have a batch.
const BATCH_TARGETS: usize = 10;
/// How many sources each batch has: the first of the pairs' sources.
pub const BATCH_SOURCES: usize = 100;

/// The pairs and batches timed on one network.
pub struct Workload {
    /// Each source with a target among the first nodes its search settles.
    pub local_pairs: Vec<(NodeId, NodeId)>,
    /// Each source with a target drawn from all nodes.
    pub long_pairs: Vec<(NodeId, NodeId)>,
    /// The targets of the batches, each queried from `batch_sources`.
    pub batch_targets: Vec<NodeId>,
    pub batch_sources: Vec<NodeId>,
}

/// The checked answer to every query of a [`Workload`], in its order.
pub struct Answers {
    pub local: Vec<Option<i64>>,
    pub long: Vec<Option<i64>>,
    /// For each batch target, the distance from each batch source.
    pub batches: Vec<Vec<Option<i64>>>,
}

impl Workload {
    /// Draws the queries on `graph` from fixed seeds.
    pub fn draw(graph: &Digraph, weights: &[i64]) -> Self {
        let sources = nodes(graph, SOURCES, 1);
        let long_targets = nodes(graph, SOURCES, 2);
        let mut ranks = vec![0; SOURCES];
        fill_weights(&mut ranks, 1..=LOCAL_RANK as i64 - 1, 3).unwrap();
        let mut search = DijkstraToTarget::new(graph, weights);
        let local_pairs = sources
            .iter()
            .zip(ranks)
            .map(|(&source, rank)| {
                let settled = search.settled(source, LOCAL_RANK);
                (source, settled[(rank as usize).min(settled.len() - 1)])
            })
            .collect();
        Self {
            local_pairs,
            long_pairs: sources.iter().copied().zip(long_targets).collect(),
            batch_targets: nodes(graph, BATCH_TARGETS, 4),
            batch_sources: sources[..BATCH_SOURCES].to_vec(),
        }
    }

    /// Answers every query with every contender of `router` and with the reverse solve,
    /// checks each answer against the library's full Dijkstra solve from its source, and
    /// returns the answers.
    ///
    /// # Panics
    ///
    /// If an answer differs from Dijkstra's.
    pub fn checked_answers(&self, router: &mut Router<'_>) -> Answers {
        let mut answers = Answers {
            local: Vec::with_capacity(self.local_pairs.len()),
            long: Vec::with_capacity(self.long_pairs.len()),
            batches: Vec::with_capacity(self.batch_targets.len()),
        };
        let mut by_reverse = Vec::new();
        let reverse_answers: Vec<Vec<Option<i64>>> = self
            .batch_targets
            .iter()
            .map(|&target| {
                router.distances_by_reverse_solve(&self.batch_sources, target, &mut by_reverse);
                by_reverse.clone()
            })
            .collect();
        for (index, (&(source, local), &(_, long))) in self.local_pairs.iter().zip(&self.long_pairs).enumerate() {
            let reference = router.reference_distances(source);
            answers.local.push(checked(router, source, local, &reference));
            answers.long.push(checked(router, source, long, &reference));
            if index < self.batch_sources.len() {
                for (&target, by_reverse) in self.batch_targets.iter().zip(&reverse_answers) {
                    let expected = reference[target.index()];
                    assert_eq!(
                        by_reverse[index], expected,
                        "reverse solve from {target:?} to {source:?}"
                    );
                    checked(router, source, target, &reference);
                }
            }
        }
        answers.batches = reverse_answers;
        answers
    }
}

/// Returns the distance from `source` to `target`, after checking that every contender
/// finds the one in `reference`.
fn checked(router: &mut Router<'_>, source: NodeId, target: NodeId, reference: &[Option<i64>]) -> Option<i64> {
    let expected = reference[target.index()];
    for contender in router.contenders() {
        let found = router.distance(contender, source, target);
        assert_eq!(found, expected, "{} from {source:?} to {target:?}", contender.label());
    }
    expected
}

/// Returns `count` nodes of `graph` drawn from `seed`.
fn nodes(graph: &Digraph, count: usize, seed: u64) -> Vec<NodeId> {
    let mut ids = vec![0; count];
    fill_weights(&mut ids, 0..=i64::from(graph.node_count()) - 1, seed).unwrap();
    ids.into_iter().map(|id| NodeId::new(id as u32)).collect()
}
