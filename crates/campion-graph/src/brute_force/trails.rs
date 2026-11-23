//! The oracle of Euler trails.

use std::collections::HashSet;

use super::BruteForceError;
use crate::NodeId;
use crate::euler::Instance;

/// The most edges whose orders [`has_euler_trail`] and [`has_euler_circuit`] agree to
/// search.
pub const MAX_EULER_EDGES: usize = 16;

/// Returns whether some order of the edges of `instance` forms a trail: each edge once,
/// along either of its arcs in a graph and forward in a digraph, each starting where the
/// one before ends. A graph without edges has the empty trail.
///
/// ```
/// use campion_graph::euler::Instance;
/// use campion_graph::{Digraph, brute_force};
///
/// let path = Instance::Directed(Digraph::from_edges(3, &[0, 1], &[1, 2])?);
/// assert!(brute_force::has_euler_trail(&path)?);
/// assert!(!brute_force::has_euler_circuit(&path)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyEulerEdges`] without searching if there are more
/// than [`MAX_EULER_EDGES`] edges.
pub fn has_euler_trail(instance: &Instance) -> Result<bool, BruteForceError> {
    has_euler_walk(instance, false)
}

/// Returns whether some order of the edges of `instance` forms a trail, as
/// [`has_euler_trail`] defines it, that ends where it starts, with its limit.
pub fn has_euler_circuit(instance: &Instance) -> Result<bool, BruteForceError> {
    has_euler_walk(instance, true)
}

fn has_euler_walk(instance: &Instance, is_closed: bool) -> Result<bool, BruteForceError> {
    let edges = instance.edges().len();
    if edges > MAX_EULER_EDGES {
        return Err(BruteForceError::TooManyEulerEdges { edges });
    }
    if edges == 0 {
        return Ok(true);
    }
    Ok((0..instance.node_count()).map(NodeId::new).any(|start| {
        let mut search = OrderSearch {
            instance,
            start,
            is_closed,
            dead_ends: HashSet::new(),
        };
        search.completes(start, 0)
    }))
}

/// A search over the orders of the edges, from `start`, that remembers the states from
/// which no order completes.
struct OrderSearch<'a> {
    instance: &'a Instance,
    start: NodeId,
    is_closed: bool,
    /// Pairs of a bit set of used edges and the node the walk stands at.
    dead_ends: HashSet<(u32, NodeId)>,
}

impl OrderSearch<'_> {
    /// Returns whether the walk at `node`, having used the edges of bit set `used`, can go
    /// on to use the rest, ending at the start if the walk must be closed.
    fn completes(&mut self, node: NodeId, used: u32) -> bool {
        let edges = self.instance.edges();
        if used.count_ones() as usize == edges.len() {
            return !self.is_closed || node == self.start;
        }
        if self.dead_ends.contains(&(used, node)) {
            return false;
        }
        let is_directed = matches!(self.instance, Instance::Directed(_));
        for (edge, &[first, second]) in edges.iter().enumerate() {
            if used >> edge & 1 == 1 {
                continue;
            }
            let next = if first == node {
                second
            } else if second == node && !is_directed {
                first
            } else {
                continue;
            };
            if self.completes(next, used | 1 << edge) {
                return true;
            }
        }
        self.dead_ends.insert((used, node));
        false
    }
}
