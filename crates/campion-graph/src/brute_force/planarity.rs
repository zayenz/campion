//! The oracle of planarity.

use std::collections::BTreeSet;

use super::parameters::adjacency_masks;
use super::{BruteForceError, MAX_MINOR_NODES};
use crate::Graph;

/// Decides whether `graph` is planar, with the meaning of [`planarity`](crate::planarity), by
/// Wagner's theorem: a graph is planar exactly when no contraction of it contains K5 or K3,3.
/// It tries every way to contract edges, one after another.
///
/// ```
/// use campion_graph::generators::complete;
/// use campion_graph::brute_force;
///
/// assert_eq!(brute_force::is_planar(&complete(4)?), Ok(true));
/// assert_eq!(brute_force::is_planar(&complete(5)?), Ok(false));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyMinorNodes`] without searching if there are more than
/// [`MAX_MINOR_NODES`] nodes.
pub fn is_planar(graph: &Graph) -> Result<bool, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_MINOR_NODES {
        return Err(BruteForceError::TooManyMinorNodes { nodes });
    }
    let start = adjacency_masks(graph);
    let mut seen = BTreeSet::from([start.clone()]);
    let mut pending = vec![start];
    while let Some(adjacent) = pending.pop() {
        if contains_kuratowski_graph(&adjacent) {
            return Ok(false);
        }
        for second in 0..adjacent.len() {
            for first in (0..second).filter(|&first| adjacent[second] >> first & 1 == 1) {
                let contracted = contract(&adjacent, first, second);
                if seen.insert(contracted.clone()) {
                    pending.push(contracted);
                }
            }
        }
    }
    Ok(true)
}

/// Returns whether five nodes are all joined to each other, or three nodes have three common
/// neighbours.
fn contains_kuratowski_graph(adjacent: &[u32]) -> bool {
    let members = |set: u32| (0..adjacent.len()).filter(move |&node| set >> node & 1 == 1);
    (0..1_u32 << adjacent.len()).any(|set| match set.count_ones() {
        3 => {
            let common = members(set).fold(u32::MAX, |common, node| common & adjacent[node]);
            common.count_ones() >= 3
        }
        5 => members(set).all(|node| (adjacent[node] | 1 << node) & set == set),
        _ => false,
    })
}

/// Contracts the edge between `first` and `second`, where `first < second`: joins `first` to
/// the neighbours of both, and removes `second`, so later nodes move down by one.
fn contract(adjacent: &[u32], first: usize, second: usize) -> Vec<u32> {
    let below_second = (1_u32 << second) - 1;
    let mut contracted = Vec::with_capacity(adjacent.len() - 1);
    for (node, &neighbours) in adjacent.iter().enumerate() {
        if node == second {
            continue;
        }
        let mut merged = neighbours;
        if node == first {
            merged = (merged | adjacent[second]) & !(1 << first);
        } else if merged >> second & 1 == 1 {
            merged |= 1 << first;
        }
        contracted.push(merged & below_second | merged >> (second + 1) << second);
    }
    contracted
}
