//! The greedy double clique cover, as the [parent module](super#the-greedy-cover)
//! describes.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use campion_graph::{NodeId, SimpleGraph};

use super::DoubleCliqueCover;

/// How many cliques of a cover must hold each node.
const DEMAND: u32 = 2;

/// Returns a cover of `graph` from maximal cliques, chosen greedily.
pub(crate) fn greedy_cover(graph: &SimpleGraph) -> DoubleCliqueCover {
    let candidates = candidate_cliques(graph);
    let mut chosen = choose_cliques(graph.node_count(), &candidates);
    drop_redundant(graph.node_count(), &candidates, &mut chosen);
    DoubleCliqueCover {
        cliques: chosen.into_iter().map(|index| candidates[index].clone()).collect(),
    }
}

/// Returns maximal cliques of `graph` that together hold every edge, and each isolated
/// node alone.
fn candidate_cliques(graph: &SimpleGraph) -> Vec<Vec<NodeId>> {
    let mut cliques: Vec<Vec<NodeId>> = Vec::new();
    // Per node, whether a clique so far holds the edge to each of its neighbours. Only the
    // entry at the lower end of an edge is kept up to date.
    let mut is_held: Vec<Vec<bool>> = (0..graph.node_count())
        .map(|node| vec![false; graph.neighbours(NodeId::new(node)).len()])
        .collect();
    for node in (0..graph.node_count()).map(NodeId::new) {
        let neighbours = graph.neighbours(node);
        if neighbours.is_empty() {
            cliques.push(vec![node]);
        }
        for (index, &neighbour) in neighbours.iter().enumerate() {
            if neighbour < node || is_held[node.index()][index] {
                continue;
            }
            let clique = maximal_clique(graph, node, neighbour);
            for (position, &lower) in clique.iter().enumerate() {
                for higher in &clique[position + 1..] {
                    let index = graph
                        .neighbours(lower)
                        .binary_search(higher)
                        .expect("the nodes of a clique are adjacent");
                    is_held[lower.index()][index] = true;
                }
            }
            cliques.push(clique);
        }
    }
    cliques
}

/// Returns a maximal clique that holds the adjacent nodes `first` and `second`, in
/// ascending order. It adds the common neighbour that is adjacent to most of the other
/// common neighbours, the lowest of them on a tie, until none is left.
fn maximal_clique(graph: &SimpleGraph, first: NodeId, second: NodeId) -> Vec<NodeId> {
    let mut clique = vec![first, second];
    let mut common = intersection(graph.neighbours(first), graph.neighbours(second));
    while let Some((next, remaining)) = common
        .iter()
        .map(|&node| (node, intersection(graph.neighbours(node), &common)))
        .max_by_key(|(node, remaining)| (remaining.len(), Reverse(*node)))
    {
        clique.push(next);
        common = remaining;
    }
    clique.sort_unstable();
    clique
}

/// Returns the nodes that two lists in ascending order share, in ascending order.
fn intersection(first: &[NodeId], second: &[NodeId]) -> Vec<NodeId> {
    let (shorter, longer) = if first.len() <= second.len() {
        (first, second)
    } else {
        (second, first)
    };
    shorter
        .iter()
        .copied()
        .filter(|node| longer.binary_search(node).is_ok())
        .collect()
}

/// Chooses cliques of `candidates`, by index and with repeats, until they hold each of
/// `node_count` nodes [`DEMAND`] times. Each step takes the clique that holds most nodes
/// still in demand. Ties go to the clique chosen least often so far, which spreads the
/// cover over overlapping cliques where repeating one would cover its nodes no better
/// than a partition does, and then to the lowest index.
fn choose_cliques(node_count: u32, candidates: &[Vec<NodeId>]) -> Vec<usize> {
    let mut demand = vec![DEMAND; node_count as usize];
    let mut use_counts = vec![0_u32; candidates.len()];
    let mut chosen = Vec::new();
    // Every clique with nodes in demand, under its number of them when it was pushed. That
    // number only falls, so a clique at the top whose number still holds is the best.
    let mut queue: BinaryHeap<(usize, Reverse<u32>, Reverse<usize>)> = (0..)
        .zip(candidates)
        .map(|(index, clique)| (clique.len(), Reverse(0), Reverse(index)))
        .collect();
    while let Some((queued_gain, _, Reverse(index))) = queue.pop() {
        let gain_of = |demand: &[u32]| candidates[index].iter().filter(|node| demand[node.index()] > 0).count();
        let mut gain = gain_of(&demand);
        if gain == queued_gain {
            chosen.push(index);
            use_counts[index] += 1;
            for node in &candidates[index] {
                demand[node.index()] = demand[node.index()].saturating_sub(1);
            }
            gain = gain_of(&demand);
        }
        if gain > 0 {
            queue.push((gain, Reverse(use_counts[index]), Reverse(index)));
        }
    }
    chosen
}

/// Drops each clique of `chosen` whose nodes the others hold [`DEMAND`] times, the first
/// chosen first.
fn drop_redundant(node_count: u32, candidates: &[Vec<NodeId>], chosen: &mut Vec<usize>) {
    let mut coverage = vec![0_u32; node_count as usize];
    for node in chosen.iter().flat_map(|&index| &candidates[index]) {
        coverage[node.index()] += 1;
    }
    chosen.retain(|&index| {
        let clique = &candidates[index];
        let is_redundant = clique.iter().all(|node| coverage[node.index()] > DEMAND);
        if is_redundant {
            for node in clique {
                coverage[node.index()] -= 1;
            }
        }
        !is_redundant
    });
}
