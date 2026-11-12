use super::{NotATree, RootedTree};
use crate::{Graph, NodeId};

/// Answers lowest common ancestor queries on a tree with a fixed root, from
/// [`LowestCommonAncestors::new`].
///
/// It keeps a sparse table of range minima over a depth-first preorder, so
/// preprocessing takes O(n log n) time and space for n nodes and each query constant
/// time. This is the Euler tour method, with the tour cut to one entry per node: in
/// preorder, the lowest common ancestor of two distinct nodes is the shallowest parent
/// of a node after the first of them, up to and including the second.
///
/// - M. A. Bender and M. Farach-Colton, The LCA problem revisited, LATIN 2000.
#[derive(Debug, Clone)]
pub struct LowestCommonAncestors {
    /// Each node's position in the preorder, indexed by [`NodeId`].
    positions: Vec<u32>,
    /// Each node's distance in edges from the root, indexed by [`NodeId`].
    depths: Vec<u32>,
    /// Row `k` holds, per position `i`, the shallowest parent of the nodes at positions
    /// `i .. i + 2^k`. Row 0 holds the parent of each position's node, and the root,
    /// at position 0, as its own parent.
    shallowest_parents: Vec<Vec<NodeId>>,
}

impl LowestCommonAncestors {
    /// Prepares queries on `tree` hung from `root`, or returns [`NotATree`] if `tree` is
    /// not a tree.
    ///
    /// Panics if the graph has no node `root`.
    pub fn new(tree: &Graph, root: NodeId) -> Result<Self, NotATree> {
        let RootedTree { order, parents, depths } = RootedTree::new(tree, root)?;
        let mut positions = vec![0; order.len()];
        for (position, node) in order.iter().enumerate() {
            positions[node.index()] = position as u32;
        }
        let mut shallowest_parents = vec![order.iter().map(|node| parents[node.index()]).collect::<Vec<_>>()];
        let mut width = 1;
        while 2 * width <= order.len() {
            let row = shallowest_parents.last().expect("row 0 exists");
            let next = (0..=order.len() - 2 * width)
                .map(|start| shallower(&depths, row[start], row[start + width]))
                .collect();
            shallowest_parents.push(next);
            width *= 2;
        }
        Ok(Self {
            positions,
            depths,
            shallowest_parents,
        })
    }

    /// Returns the deepest node that is an ancestor of both `a` and `b`, where a node
    /// counts as its own ancestor.
    ///
    /// Panics if the tree has no node `a` or `b`.
    pub fn lca(&self, a: NodeId, b: NodeId) -> NodeId {
        if a == b {
            return a;
        }
        let (a, b) = (self.positions[a.index()] as usize, self.positions[b.index()] as usize);
        let (first, last) = (a.min(b) + 1, a.max(b));
        let level = (last - first + 1).ilog2() as usize;
        let row = &self.shallowest_parents[level];
        shallower(&self.depths, row[first], row[last + 1 - (1 << level)])
    }
}

/// Returns whichever of `a` and `b` is closer to the root.
fn shallower(depths: &[u32], a: NodeId, b: NodeId) -> NodeId {
    if depths[b.index()] < depths[a.index()] { b } else { a }
}
