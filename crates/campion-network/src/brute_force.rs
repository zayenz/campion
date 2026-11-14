//! The oracle that tests compare the distance measures with: every distance at once, by
//! the Floyd-Warshall algorithm, written from the definitions.
//!
//! ```
//! use campion_graph::{Graph, NodeId};
//! use campion_network::brute_force::DistanceMatrix;
//!
//! // A triangle with a pendant node 3 on node 2, and a self-loop on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2, 0], &[1, 2, 0, 3, 0])?;
//! let matrix = DistanceMatrix::of(&graph);
//!
//! assert_eq!(matrix.distance(NodeId::new(0), NodeId::new(3)), Some(2));
//! assert_eq!(matrix.diameter(), Ok(2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It shares nothing with the searches: it walks the input's edges rather than the
//! simple graph, ignores self-loops, and gives each edge length 1, so parallel edges
//! count once. It takes O(n³) time and O(n²) space, so it serves small graphs only.

use campion_graph::{Graph, NodeId};

use crate::diameter::DiameterError;

/// The distance between every two nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceMatrix {
    nodes: u32,
    /// The distance from node s to node t at s · n + t, or `None` if s cannot reach t.
    distances: Vec<Option<u64>>,
}

impl DistanceMatrix {
    /// Finds every distance of `graph`, counting edges, by the Floyd-Warshall algorithm.
    pub fn of(graph: &Graph) -> Self {
        let nodes = graph.node_count() as usize;
        let mut distances = vec![None; nodes * nodes];
        for node in 0..nodes {
            distances[node * nodes + node] = Some(0);
        }
        for &[first, second] in graph.edges() {
            if first != second {
                distances[first.index() * nodes + second.index()] = Some(1);
                distances[second.index() * nodes + first.index()] = Some(1);
            }
        }
        // Every distance is below n, so a sum of two cannot overflow.
        for via in 0..nodes {
            for from in 0..nodes {
                let Some(first) = distances[from * nodes + via] else {
                    continue;
                };
                for to in 0..nodes {
                    let Some(second) = distances[via * nodes + to] else {
                        continue;
                    };
                    let entry = &mut distances[from * nodes + to];
                    if entry.is_none_or(|distance| first + second < distance) {
                        *entry = Some(first + second);
                    }
                }
            }
        }
        Self {
            nodes: nodes as u32,
            distances,
        }
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> u32 {
        self.nodes
    }

    /// Returns the distance from `from` to `to`, or `None` if `from` cannot reach `to`.
    /// Panics if either is not a node.
    pub fn distance(&self, from: NodeId, to: NodeId) -> Option<u64> {
        let nodes = self.nodes as usize;
        assert!(
            from.index() < nodes && to.index() < nodes,
            "the matrix has {nodes} nodes"
        );
        self.distances[from.index() * nodes + to.index()]
    }

    /// Returns the diameter, the largest distance, or the reason there is none, as
    /// [`diameter::solve`](crate::diameter::solve) defines it.
    pub fn diameter(&self) -> Result<u64, DiameterError> {
        if self.nodes == 0 {
            return Err(DiameterError::Empty);
        }
        let mut largest = 0;
        for &distance in &self.distances {
            largest = largest.max(distance.ok_or(DiameterError::Disconnected)?);
        }
        Ok(largest)
    }
}
