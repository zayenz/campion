use crate::NodeId;

/// Disjoint sets of nodes, each starting alone in its own set.
///
/// [`find`](Self::find) compresses paths as it walks, so it takes `&mut self`.
///
/// ```
/// use campion_graph::{NodeId, UnionFind};
///
/// let (first, second, third) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
/// let mut sets = UnionFind::new(3);
///
/// assert!(sets.union(first, second));
/// assert!(!sets.union(second, first));
/// assert_eq!(sets.find(first), sets.find(second));
/// assert_ne!(sets.find(first), sets.find(third));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnionFind {
    parents: Vec<NodeId>,
    // A rank bounds the height of its tree and grows only when two trees of
    // equal rank merge, so it stays below 33 for `u32` node ids.
    ranks: Vec<u8>,
}

impl UnionFind {
    /// Creates `node_count` sets of one node each.
    pub fn new(node_count: u32) -> Self {
        Self {
            parents: (0..node_count).map(NodeId::new).collect(),
            ranks: vec![0; node_count as usize],
        }
    }

    /// Makes `node_count` sets of one node each, keeping the buffers.
    pub(crate) fn reset(&mut self, node_count: u32) {
        self.parents.clear();
        self.parents.extend((0..node_count).map(NodeId::new));
        self.ranks.clear();
        self.ranks.resize(node_count as usize, 0);
    }

    /// Makes each of `nodes` a set of its own again. `nodes` must hold whole sets,
    /// because a node left out could still point at one of them.
    pub(crate) fn release(&mut self, nodes: &[NodeId]) {
        for &node in nodes {
            self.parents[node.index()] = node;
            self.ranks[node.index()] = 0;
        }
    }

    /// Returns the representative of `node`'s set. Two nodes are in one set
    /// exactly when their representatives are equal, and a representative lasts
    /// until the next [`union`](Self::union).
    ///
    /// Panics if there is no node `node`.
    pub fn find(&mut self, node: NodeId) -> NodeId {
        let mut current = node;
        loop {
            let parent = self.parents[current.index()];
            if parent == current {
                return current;
            }
            // Path halving: each visited node skips its parent.
            let grandparent = self.parents[parent.index()];
            self.parents[current.index()] = grandparent;
            current = grandparent;
        }
    }

    /// Merges the sets of `first` and `second`. Returns `false` if they were
    /// already one set.
    ///
    /// Panics if there is no such node.
    pub fn union(&mut self, first: NodeId, second: NodeId) -> bool {
        let (first, second) = (self.find(first), self.find(second));
        if first == second {
            return false;
        }
        let (lower, higher) = if self.ranks[first.index()] < self.ranks[second.index()] {
            (first, second)
        } else {
            (second, first)
        };
        self.parents[lower.index()] = higher;
        if self.ranks[lower.index()] == self.ranks[higher.index()] {
            self.ranks[higher.index()] += 1;
        }
        true
    }
}
