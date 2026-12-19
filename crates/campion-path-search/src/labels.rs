//! The labels of a search between two nodes, which a reused workspace resets node by node.

use campion_graph::{EdgeId, NodeId};

use crate::single_source::Network;

/// Each node's tentative distance from a search's start and the edge that last improved
/// it. A reset clears only the nodes the last search reached, so a search that stops early
/// costs no more than the part of the graph it reached.
#[derive(Debug, Clone, Default)]
pub(crate) struct Labels {
    /// Each node's tentative distance, `i64::MAX` if the search has not reached it.
    distances: Vec<i64>,
    /// The edge by which each reached node was last improved, `None` for the start.
    parents: Vec<Option<EdgeId>>,
    /// The nodes the search reached, so that the next reset clears only those.
    touched: Vec<NodeId>,
}

impl Labels {
    /// Clears the last search's labels and makes room for `nodes` nodes, so that the next
    /// search allocates nothing.
    pub(crate) fn reset(&mut self, nodes: usize) {
        for node in self.touched.drain(..) {
            self.distances[node.index()] = i64::MAX;
            self.parents[node.index()] = None;
        }
        if self.distances.len() < nodes {
            self.distances.resize(nodes, i64::MAX);
            self.parents.resize(nodes, None);
        }
        self.touched.reserve(nodes);
    }

    /// Returns the tentative distance of `node`, `i64::MAX` if the search has not reached it.
    pub(crate) fn distance(&self, node: NodeId) -> i64 {
        self.distances[node.index()]
    }

    /// Returns whether the search has reached `node`.
    pub(crate) fn has_reached(&self, node: NodeId) -> bool {
        self.distances[node.index()] != i64::MAX
    }

    /// Returns the edge by which `node` was last improved, or `None` for the start and for
    /// a node the search has not reached.
    pub(crate) fn parent(&self, node: NodeId) -> Option<EdgeId> {
        self.parents[node.index()]
    }

    /// Gives `node` a distance below its current one, reached through `parent`, or through
    /// none at the start.
    pub(crate) fn improve(&mut self, node: NodeId, distance: i64, parent: Option<EdgeId>) {
        if self.distances[node.index()] == i64::MAX {
            self.touched.push(node);
        }
        self.distances[node.index()] = distance;
        self.parents[node.index()] = parent;
    }

    /// Appends to `path` the edges by which a forward search reached `node` from its start,
    /// in path order.
    pub(crate) fn trace_forward(&self, network: Network<'_>, node: NodeId, path: &mut Vec<EdgeId>) {
        let first = path.len();
        let mut node = node;
        while let Some(edge) = self.parent(node) {
            path.push(edge);
            node = network
                .tail_entering(edge, node)
                .expect("a parent edge enters the node it reached");
        }
        path[first..].reverse();
    }
}
