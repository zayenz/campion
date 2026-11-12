//! Lowest common ancestors and isomorphism of trees.
//!
//! A tree here is a [`Graph`] with at least one node that is connected and has one edge
//! fewer than nodes, so it has no cycle, self-loop or parallel edge. Every function
//! returns [`NotATree`] for any other graph, and none recurses, so deep trees cannot
//! overflow the stack.
//!
//! [`LowestCommonAncestors`] answers which node is the deepest common ancestor of two
//! nodes, for a chosen root, in constant time after O(n log n) preprocessing:
//!
//! ```
//! use campion_graph::tree::LowestCommonAncestors;
//! use campion_graph::{Graph, NodeId};
//!
//! // 0 is the root, with children 1 and 2; 3 and 4 hang below 1.
//! let tree = Graph::from_edges(5, &[0, 0, 1, 1], &[1, 2, 3, 4])?;
//! let ancestors = LowestCommonAncestors::new(&tree, NodeId::new(0))?;
//!
//! assert_eq!(ancestors.lca(NodeId::new(3), NodeId::new(4)), NodeId::new(1));
//! assert_eq!(ancestors.lca(NodeId::new(3), NodeId::new(2)), NodeId::new(0));
//! assert_eq!(ancestors.lca(NodeId::new(1), NodeId::new(4)), NodeId::new(1));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`rooted_canonical_form`] and [`canonical_form`] describe a tree up to relabelling of
//! its nodes, so two trees are isomorphic exactly when their forms are equal, which
//! [`rooted_isomorphic`] and [`isomorphic`] decide:
//!
//! ```
//! use campion_graph::tree::{isomorphic, rooted_isomorphic};
//! use campion_graph::{Graph, NodeId};
//!
//! let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let relabelled = Graph::from_edges(3, &[2, 0], &[0, 1])?;
//!
//! assert!(isomorphic(&path, &relabelled)?);
//! assert!(rooted_isomorphic(&path, NodeId::new(1), &relabelled, NodeId::new(0))?);
//! assert!(!rooted_isomorphic(&path, NodeId::new(0), &relabelled, NodeId::new(0))?);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod ancestors;
mod isomorphism;

use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub use ancestors::LowestCommonAncestors;
pub use isomorphism::{CanonicalForm, canonical_form, isomorphic, rooted_canonical_form, rooted_isomorphic};

use crate::{Graph, NodeId};

/// The error for a graph that is not a tree: it has no node, is disconnected, or has a
/// cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotATree;

impl Display for NotATree {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("the graph is not a tree")
    }
}

impl Error for NotATree {}

/// A tree hung from a root, with its nodes in a depth-first preorder, so that each
/// subtree takes a contiguous run of positions starting at its root.
struct RootedTree {
    /// The nodes in preorder, the root first.
    order: Vec<NodeId>,
    /// Each node's parent, indexed by [`NodeId`]; the root is its own parent.
    parents: Vec<NodeId>,
    /// Each node's distance in edges from the root, indexed by [`NodeId`].
    depths: Vec<u32>,
}

impl RootedTree {
    /// Hangs `tree` from `root`, or returns [`NotATree`] if `tree` is not a tree.
    ///
    /// Panics if the graph has no node `root`.
    fn new(tree: &Graph, root: NodeId) -> Result<Self, NotATree> {
        let nodes = tree.node_count() as usize;
        assert!(root.index() < nodes, "the graph has no node {}", root.index());
        if tree.edge_count() as usize != nodes - 1 {
            return Err(NotATree);
        }
        let mut order = Vec::with_capacity(nodes);
        let mut parents = vec![root; nodes];
        let mut depths = vec![0; nodes];
        let mut seen = vec![false; nodes];
        seen[root.index()] = true;
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            order.push(node);
            for &child in tree.neighbours(node) {
                if child == parents[node.index()] && node != root {
                    continue;
                }
                // Reaching a node again closes a cycle. A parallel edge to the parent
                // closes none here, but then the edges cannot connect every node.
                if seen[child.index()] {
                    return Err(NotATree);
                }
                seen[child.index()] = true;
                parents[child.index()] = node;
                depths[child.index()] = depths[node.index()] + 1;
                stack.push(child);
            }
        }
        if order.len() != nodes {
            return Err(NotATree);
        }
        Ok(Self { order, parents, depths })
    }
}
