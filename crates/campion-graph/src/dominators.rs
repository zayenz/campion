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
//! [`DominatorWorkspace`] gives the same answers to a caller that solves again and again,
//! because it keeps its buffers between solves. [`Instance::in_view`] restricts an
//! instance to what a [`View`] shows, so a caller can hide nodes and edges between solves
//! without rebuilding the graph. The solve then searches only visible arcs, in both
//! directions, and the check confirms the result against the same arcs. A view that hides
//! the root is refused with [`RefusedView::HidesRoot`].
//!
//! # Reachability and special arcs
//!
//! A node the root cannot reach has no dominator: its entry is `None`, as is the
//! root's, and it is absent from the low-high order. A hidden node, and a node the root
//! reaches only through hidden edges, counts as unreachable. Arcs from such a node change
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
//! 2. Every visible arc from a node of the tree into another node but the root enters a node of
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

use crate::{Digraph, NodeId, View, ViewError};

mod check;
mod lengauer_tarjan;
mod low_high;

pub use check::Violation;

/// A digraph with a root that is one of its nodes, and the view of the graph that a solve
/// searches and a claimed dominator tree is checked against.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Digraph,
    root: NodeId,
    view: View<'a>,
}

impl<'a> Instance<'a> {
    /// Checks that `root` is a node of `graph`. The instance sees the whole graph.
    pub fn new(graph: &'a Digraph, root: NodeId) -> Result<Self, UnknownRoot> {
        let nodes = graph.node_count();
        if root.index() >= nodes as usize {
            return Err(UnknownRoot { root, nodes });
        }
        Ok(Self {
            graph,
            root,
            view: View::ALL,
        })
    }

    /// Returns this instance seeing only what `view` shows of the graph, in place of what
    /// it saw before. A view that does not fit the graph, or that hides the root, is
    /// refused: with no root there is no dominator tree to find or to check.
    pub fn in_view<'v>(self, view: View<'v>) -> Result<Instance<'v>, RefusedView>
    where
        'a: 'v,
    {
        view.confirm_fits(self.graph.node_count(), self.graph.edge_count())?;
        if !view.shows_node(self.root) {
            return Err(RefusedView::HidesRoot { root: self.root });
        }
        Ok(Instance {
            graph: self.graph,
            root: self.root,
            view,
        })
    }

    /// Returns the sources of the visible edges into `node`, in
    /// [`Digraph::in_arcs`] order.
    fn visible_sources(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.graph.in_arcs(node).iter().filter_map(move |&arc| {
            let source = self.graph.head(arc);
            self.view.shows_edge(arc.edge(), [source, node]).then_some(source)
        })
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
    let mut workspace = DominatorWorkspace::new();
    workspace.solve(instance);
    DominatorTree {
        immediate_dominators: workspace.immediate_dominators,
        low_high_order: workspace.low_high_order,
        depth_sum: workspace.depth_sum,
    }
}

/// Dominator trees with reusable buffers, for a caller that solves again as the graph's
/// view changes.
///
/// After [`solve`](Self::solve), the read methods answer as [`DominatorTree`]'s fields do
/// for that solve, until the next one. Once the workspace has solved a graph, a solve of
/// a graph with no more nodes allocates nothing, under any view. Before the first solve it
/// reads as a graph with no nodes.
///
/// ```
/// use campion_graph::dominators::{DominatorWorkspace, Instance};
/// use campion_graph::{Digraph, Mask, NodeId, View};
///
/// // Node 3 is entered from node 1 and from node 2.
/// let graph = Digraph::from_edges(4, &[0, 0, 1, 2], &[1, 2, 3, 3])?;
/// let instance = Instance::new(&graph, NodeId::new(0))?;
/// let mut workspace = DominatorWorkspace::new();
///
/// workspace.solve(&instance);
/// assert_eq!(workspace.immediate_dominators()[3], Some(NodeId::new(0)));
///
/// // Hiding the edge from node 2 leaves node 1 the only way in.
/// let mut edges = Mask::showing_all(graph.edge_count());
/// edges.hide(3);
/// let viewed = instance.in_view(View { nodes: None, edges: Some(&edges) })?;
/// workspace.solve(&viewed);
/// assert_eq!(workspace.immediate_dominators()[3], Some(NodeId::new(1)));
/// assert_eq!(
///     viewed.check_low_high(workspace.immediate_dominators(), workspace.low_high_order()),
///     Ok(())
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct DominatorWorkspace {
    immediate_dominators: Vec<Option<NodeId>>,
    low_high_order: Vec<NodeId>,
    depth_sum: u64,
    search: lengauer_tarjan::Search,
    low_high: low_high::LowHighOrder,
}

impl DominatorWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds the immediate dominator of every node that the root of `instance` reaches
    /// along what its view shows, and a low-high order of their tree. A hidden node and a
    /// node reached only through hidden edges has no dominator.
    pub fn solve(&mut self, instance: &Instance<'_>) {
        self.search.run(instance);
        self.low_high.find(instance, &self.search);

        let search = &self.search;
        let nodes = instance.graph.node_count() as usize;
        self.immediate_dominators.clear();
        self.immediate_dominators.resize(nodes, None);
        for (&node, &dominator) in search.nodes.iter().zip(&search.immediate_dominators).skip(1) {
            self.immediate_dominators[node.index()] = Some(search.nodes[dominator as usize]);
        }
        self.low_high_order.clear();
        self.low_high_order.reserve(nodes);
        self.low_high_order.extend(
            self.low_high
                .order()
                .iter()
                .map(|&vertex| search.nodes[vertex as usize]),
        );
        self.depth_sum = search.depths.iter().map(|&depth| u64::from(depth)).sum();
    }

    /// Returns each node's immediate dominator, indexed by [`NodeId`], or `None` for the
    /// root, for a hidden node and for each node the root cannot reach.
    pub fn immediate_dominators(&self) -> &[Option<NodeId>] {
        &self.immediate_dominators
    }

    /// Returns the nodes the root reaches, root first, in a low-high order of the tree.
    pub fn low_high_order(&self) -> &[NodeId] {
        &self.low_high_order
    }

    /// Returns the sum over the reachable nodes of their depth in the tree.
    pub fn depth_sum(&self) -> u64 {
        self.depth_sum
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

/// The reason [`Instance::in_view`] refused a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedView {
    /// The view's masks do not fit the graph.
    View(ViewError),
    /// The view hides the root.
    HidesRoot { root: NodeId },
}

impl From<ViewError> for RefusedView {
    fn from(error: ViewError) -> Self {
        Self::View(error)
    }
}

impl Display for RefusedView {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::View(error) => error.fmt(formatter),
            Self::HidesRoot { root } => write!(formatter, "the view hides the root {}", root.index()),
        }
    }
}

impl Error for RefusedView {}
