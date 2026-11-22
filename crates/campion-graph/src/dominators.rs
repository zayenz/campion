//! Dominator trees of a [`Digraph`], with a low-high order that certifies them.
//!
//! A node `d` dominates a node `v` when every path from the root to `v` passes through
//! `d`. Every node the root reaches is dominated by the root and by itself, and the
//! closest of its other dominators is its immediate dominator. Giving each reachable node
//! but the root its immediate dominator as a parent makes the dominator tree.
//!
//! [`Instance`] takes a graph and a root, and [`dominator_tree`] returns each node's
//! immediate dominator with a low-high order of the tree, which
//! [`Instance::check_low_high`] confirms without computing dominators:
//!
//! ```
//! use campion_graph::dominators::{Instance, dominator_tree};
//! use campion_graph::{Digraph, NodeId};
//!
//! // Two ways lead from node 0 to node 3, so only the root dominates it. Node 4 is
//! // entered only from node 3, and node 5 cannot be reached.
//! let graph = Digraph::from_edges(6, &[0, 0, 1, 2, 3, 5], &[1, 2, 3, 3, 4, 4])?;
//! let instance = Instance::new(&graph, NodeId::new(0))?;
//!
//! let tree = dominator_tree(&instance);
//! let root = Some(NodeId::new(0));
//! assert_eq!(tree.immediate_dominators, [None, root, root, root, Some(NodeId::new(3)), None]);
//! assert_eq!(tree.depth_sum, 5);
//! assert_eq!(instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Reachability and special arcs
//!
//! A node the root cannot reach has no dominator: its entry is `None`, as is the
//! root's, and it is absent from the low-high order. Arcs from such a node change
//! nothing. A self-loop is inert, as everywhere in this crate, and so is an arc into the
//! root, because no path from the root needs to return to it. Parallel arcs count as one.
//!
//! The dominator tree is a function of the graph alone, so permuting the input edges
//! leaves every immediate dominator unchanged. The low-high order depends only on which
//! arcs exist too, because the search takes each node's arcs sorted by head.
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! The simple form of Lengauer and Tarjan's algorithm, with path compression but no
//! balancing, runs on a depth-first search from the root, in O(m log n) time for n nodes
//! and m arcs. It numbers the reachable nodes in preorder, finds each node's
//! semi-dominator and relative dominator in reverse preorder, and derives the immediate
//! dominators from them in preorder. The search, the path compression and every later
//! traversal keep explicit stacks, so a path of a million nodes cannot overflow the
//! thread's stack.
//!
//! The low-high order follows section 6 of Georgiadis and Tarjan. The semi-dominators
//! give each node two parents, its parent in the search and the tail of the last arc of a
//! high path, and a colouring rule over the relative dominators shares them between two
//! independent spanning trees (Algorithm 8). Replacing their arcs by derived arcs, which
//! run between siblings of the dominator tree or from a node's immediate dominator,
//! reduces the task to ordering each node's children. Deleting the nodes one at a time,
//! each with no more children in the two trees than parents, and inserting them back in
//! reverse beside one of their parents, orders every list (Algorithm 7). The offline list
//! order of Algorithm 5 answers each "which comes first" query in constant time, so this
//! part takes O(n + m) time.
//!
//! - T. Lengauer and R. E. Tarjan, A fast algorithm for finding dominators in a
//!   flowgraph, ACM Transactions on Programming Languages and Systems 1(1), 1979.
//! - L. Georgiadis and R. E. Tarjan, Dominator tree certification and divergent spanning
//!   trees, ACM Transactions on Algorithms 12(1), 2016, arXiv:1210.8303.
//!
//! # Checking
//!
//! A preorder of the dominator tree is *low-high* when every node `v` but the root has
//! an arc from its immediate dominator, or arcs from two nodes `u` and `w` with `u`
//! before `v` and `w` after `v` in the order, where `w` is not a descendant of `v`.
//! [`Instance::check_low_high`] reads the graph and shares nothing with the search. It
//! follows Algorithm 2 of Georgiadis and Tarjan, in O(n + m) time:
//!
//! 1. The claimed dominators form a tree rooted at the root, and the order is a
//!    preorder of it.
//! 2. Every arc from a node of the tree into another node but the root enters a node of
//!    the tree, whose claimed dominator is an ancestor of the arc's tail. This is the
//!    *parent property*.
//! 3. The order is low-high.
//!
//! The second condition makes the tree hold every node the root reaches. The third makes
//! each node of the tree reachable, by induction along the order, so the tree holds
//! exactly the reachable nodes. A tree with the parent property and a low-high order is
//! the dominator tree, by Theorem 2.9 of the paper.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{Digraph, NodeId};

mod check;
mod lengauer_tarjan;
mod low_high;

pub use check::Violation;

/// A digraph with a root that is one of its nodes, which is what a solve takes and what
/// a claimed dominator tree is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Digraph,
    root: NodeId,
}

impl<'a> Instance<'a> {
    /// Checks that `root` is a node of `graph`.
    pub fn new(graph: &'a Digraph, root: NodeId) -> Result<Self, UnknownRoot> {
        let nodes = graph.node_count();
        if root.index() >= nodes as usize {
            return Err(UnknownRoot { root, nodes });
        }
        Ok(Self { graph, root })
    }
}

/// The dominator tree of an [`Instance`], from [`dominator_tree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DominatorTree {
    /// Each node's immediate dominator, indexed by [`NodeId`], or `None` for the root and
    /// for each node the root cannot reach.
    pub immediate_dominators: Vec<Option<NodeId>>,
    /// The nodes the root reaches, root first, in a low-high order of the tree, which
    /// [`Instance::check_low_high`] takes as the certificate.
    pub low_high_order: Vec<NodeId>,
    /// The sum over the reachable nodes of their depth in the tree, where the root has
    /// depth zero. A path of n nodes gives the largest sum, n(n − 1)/2, which is below
    /// 2⁶³ for any `u32` node count, so the sum cannot overflow.
    pub depth_sum: u64,
}

/// Finds the immediate dominator of every node that the root of `instance` reaches, and
/// a low-high order of their tree.
pub fn dominator_tree(instance: &Instance<'_>) -> DominatorTree {
    let search = lengauer_tarjan::search(instance.graph, instance.root);
    let depths = search.depths();
    let order = low_high::order(instance.graph, &search, &depths);

    let mut immediate_dominators = vec![None; instance.graph.node_count() as usize];
    for (&node, &dominator) in search.nodes.iter().zip(&search.immediate_dominators).skip(1) {
        immediate_dominators[node.index()] = Some(search.nodes[dominator as usize]);
    }
    DominatorTree {
        immediate_dominators,
        low_high_order: order.iter().map(|&vertex| search.nodes[vertex as usize]).collect(),
        depth_sum: depths.iter().map(|&depth| u64::from(depth)).sum(),
    }
}

/// The reason an [`Instance`] could not be built: the graph has no node `root`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownRoot {
    pub root: NodeId,
    pub nodes: u32,
}

impl Display for UnknownRoot {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the graph has {} nodes and no root {}",
            self.nodes,
            self.root.index()
        )
    }
}

impl Error for UnknownRoot {}
