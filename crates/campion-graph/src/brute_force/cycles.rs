//! The oracle of simple cycles.

use super::{BruteForceError, MAX_EDGES};
use crate::{Digraph, EdgeId};

/// Lists the simple cycles of `graph`, with the meaning of
/// [`cycles`](crate::cycles), by trying every set of edges and keeping those that form
/// one closed walk with no repeated node. Each cycle starts with the edge that leaves
/// its lowest node, as there, but the cycles come in a different order.
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more than
/// [`MAX_EDGES`] edges.
pub fn simple_cycles(graph: &Digraph) -> Result<Vec<Vec<EdgeId>>, BruteForceError> {
    let edges = graph.edge_count() as usize;
    if edges > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges { edges });
    }
    Ok((1..1u32 << edges).filter_map(|set| cycle_of(graph, set)).collect())
}

/// Returns the edges of bit set `set` in cycle order from its lowest node, if they form
/// one simple cycle: every node they touch has one of them leaving it and one entering
/// it, and a walk from the lowest node takes all of them before it returns.
fn cycle_of(graph: &Digraph, set: u32) -> Option<Vec<EdgeId>> {
    let members: Vec<EdgeId> = (0..graph.edge_count())
        .filter(|&edge| set >> edge & 1 == 1)
        .map(EdgeId::new)
        .collect();
    let mut leaving = vec![None; graph.node_count() as usize];
    let mut entering = vec![0u32; graph.node_count() as usize];
    for &edge in &members {
        let [source, target] = graph.ends(edge);
        if leaving[source.index()].replace(edge).is_some() {
            return None;
        }
        entering[target.index()] += 1;
    }
    let is_balanced = |node: usize| u32::from(leaving[node].is_some()) == entering[node];
    if !(0..leaving.len()).all(is_balanced) {
        return None;
    }
    let lowest = (members.iter().map(|&edge| graph.ends(edge)[0]).min()).expect("the set is not empty");
    let mut walk = Vec::new();
    let mut node = lowest;
    loop {
        let edge = leaving[node.index()].expect("every touched node has an edge leaving it");
        walk.push(edge);
        node = graph.ends(edge)[1];
        if node == lowest {
            break;
        }
    }
    (walk.len() == members.len()).then_some(walk)
}
