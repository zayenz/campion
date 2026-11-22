//! The clusters and neighbourhoods of LNS, as the
//! [module documentation](super) describes them.

use std::collections::VecDeque;

use campion_core::Cost;
use campion_random::SplitMix64;

use crate::model::{Instance, NodeId};
use crate::tree_decomposition::TreeDecomposition;

/// The clusters of a tree decomposition, and the cycle that draws them.
pub(super) struct Clusters {
    clusters: Vec<Vec<NodeId>>,
    /// A permutation of the cluster indices, the order of the current round.
    cycle: Vec<usize>,
    /// The position in `cycle` of the next cluster to draw.
    next: usize,
    /// The size of the largest cluster.
    largest: usize,
}

impl Clusters {
    /// Returns the bags of `decomposition` restricted to the nodes that
    /// `is_movable` marks, without empty bags and without bags that a
    /// neighbouring bag in the tree contains; of two equal neighbouring bags,
    /// the one of lower index stays.
    pub(super) fn new(decomposition: &TreeDecomposition, is_movable: &[bool]) -> Self {
        let bags: Vec<Vec<NodeId>> = decomposition
            .bags
            .iter()
            .map(|bag| {
                let mut movable: Vec<NodeId> = bag.iter().copied().filter(|node| is_movable[node.index()]).collect();
                movable.sort_unstable();
                movable
            })
            .collect();
        let mut is_kept: Vec<bool> = bags.iter().map(|bag| !bag.is_empty()).collect();
        for &[first, second] in &decomposition.edges {
            for (bag, other) in [(first, second), (second, first)] {
                let is_contained = contains(&bags[other], &bags[bag]);
                if is_contained && (bags[bag].len() < bags[other].len() || other < bag) {
                    is_kept[bag] = false;
                }
            }
        }
        let clusters: Vec<Vec<NodeId>> = bags
            .into_iter()
            .zip(is_kept)
            .filter_map(|(bag, is_kept)| is_kept.then_some(bag))
            .collect();
        Self {
            largest: clusters.iter().map(Vec::len).max().unwrap_or(0),
            cycle: (0..clusters.len()).collect(),
            next: clusters.len(),
            clusters,
        }
    }

    /// Returns the neighbourhood size below which a failed repair grows the
    /// size by one, Add1, rather than jumping to every movable node: the size
    /// of the largest cluster plus the number of clusters less one.
    pub(super) fn jump_size(&self) -> usize {
        (self.largest + self.clusters.len()).saturating_sub(1)
    }

    /// Returns the next cluster of the cycle, starting a new round in a fresh
    /// random order once every cluster of the last one was drawn. There must
    /// be a cluster, which there is whenever a node is movable.
    pub(super) fn draw(&mut self, random: &mut SplitMix64) -> &[NodeId] {
        if self.next == self.cycle.len() {
            shuffle(&mut self.cycle, random);
            self.next = 0;
        }
        let cluster = self.cycle[self.next];
        self.next += 1;
        &self.clusters[cluster]
    }
}

/// Returns `size` movable nodes around `cluster`: that many of its nodes,
/// drawn uniformly, or, if it has fewer, all of them and then the movable
/// nodes that a breadth-first search over the interaction graph from them,
/// in a random order, reaches first. When the search runs out of nodes, it
/// goes on from the unreached movable node of lowest id. `size` must be at
/// most the number of movable nodes, and every node of `cluster` movable.
pub(super) fn neighbourhood<C: Cost>(
    instance: &Instance<C>,
    cluster: &[NodeId],
    size: usize,
    is_movable: &[bool],
    random: &mut SplitMix64,
) -> Vec<NodeId> {
    let mut chosen = cluster.to_vec();
    shuffle(&mut chosen, random);
    if chosen.len() >= size {
        chosen.truncate(size);
        return chosen;
    }
    let mut is_reached = vec![false; instance.node_count()];
    for node in &chosen {
        is_reached[node.index()] = true;
    }
    let mut queue: VecDeque<NodeId> = chosen.iter().copied().collect();
    let mut restarts = (0..instance.node_count()).map(NodeId::new);
    while chosen.len() < size {
        let Some(node) = queue.pop_front() else {
            let restart = restarts
                .find(|node| is_movable[node.index()] && !is_reached[node.index()])
                .expect("fewer nodes are chosen than are movable");
            is_reached[restart.index()] = true;
            chosen.push(restart);
            queue.push_back(restart);
            continue;
        };
        for &edge in instance.node(node).edges() {
            let edge = instance.edge(edge);
            let neighbour = if edge.first() == node {
                edge.second()
            } else {
                edge.first()
            };
            if is_reached[neighbour.index()] {
                continue;
            }
            is_reached[neighbour.index()] = true;
            queue.push_back(neighbour);
            if is_movable[neighbour.index()] {
                chosen.push(neighbour);
                if chosen.len() == size {
                    break;
                }
            }
        }
    }
    chosen
}

/// Returns whether the ascending `outer` holds every node of the ascending
/// `inner`.
fn contains(outer: &[NodeId], inner: &[NodeId]) -> bool {
    inner.iter().all(|node| outer.binary_search(node).is_ok())
}

/// Puts `items` in a uniformly random order, by Fisher and Yates's method.
fn shuffle<T>(items: &mut [T], random: &mut SplitMix64) {
    for last in (1..items.len()).rev() {
        let drawn = random.below(last as u64 + 1) as usize;
        items.swap(last, drawn);
    }
}
