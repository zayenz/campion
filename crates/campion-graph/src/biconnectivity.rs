//! Bridges, cut vertices, biconnected and 2-edge-connected components, and the block-cut
//! tree of a [`Graph`].
//!
//! A bridge is an edge whose removal disconnects its ends, and a cut vertex a node whose
//! removal disconnects two of its neighbours. The blocks, or biconnected components,
//! split the edges: two edges share a block when a cycle passes through both, and an
//! edge on no cycle is a block of its own. The 2-edge-connected components split the
//! nodes: two nodes share one when no single edge separates them, which is when they
//! are joined after removing every bridge.
//!
//! [`decompose`] finds all of them in one search:
//!
//! ```
//! use campion_graph::biconnectivity::decompose;
//! use campion_graph::{EdgeId, Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a tail 2 - 3, and a doubled edge 3 - 4.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 2, 3, 3], &[1, 2, 0, 3, 4, 4])?;
//!
//! let found = decompose(&graph);
//! assert_eq!(found.bridges, [EdgeId::new(3)]);
//! assert_eq!(found.cut_vertices, [NodeId::new(2), NodeId::new(3)]);
//! assert_eq!(found.block_labels, [Some(0), Some(0), Some(0), Some(1), Some(2), Some(2)]);
//! assert_eq!(found.component_labels, [0, 0, 0, 1, 1]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Self-loops and parallel edges
//!
//! A self-loop is inert, as everywhere in this crate. It is never a bridge, makes no
//! cut vertex and joins nothing. It is in no block, so its block label is `None`, and it
//! appears in no edge of the block-cut tree. A doubled edge lies on a cycle of two
//! edges, so neither copy is a bridge, and the copies share a block.
//!
//! # Numbering
//!
//! Blocks are numbered from zero in order of their smallest edge id, and
//! 2-edge-connected components in order of their smallest node, as [`components`]
//! numbers components. Bridges and cut vertices come in ascending order. So every
//! result is deterministic, and permuting the input edges changes the members of no
//! block or component, only the block numbers.
//!
//! [`components`]: crate::components
//!
//! # The algorithm
//!
//! Hopcroft and Tarjan's low points over one depth-first search, in O(n + m) time for n
//! nodes and m edges. A node's low point is the lowest discovery number that its subtree
//! reaches by one back edge. A tree edge into a subtree whose low point is above the
//! parent's number is a bridge, and a parent whose child's low point does not reach above
//! it separates that child's subtree, which closes a block. The search is
//! [`dfs_visit`], which skips only the reverse of the arc that entered
//! a node, by edge id: a parallel edge to the parent is a back edge, which keeps the tree
//! edge from being a bridge. The search keeps its own stack, so a deep graph cannot
//! overflow the thread's.
//!
//! - J. Hopcroft and R. E. Tarjan, Algorithm 447: efficient algorithms for graph
//!   manipulation, Communications of the ACM 16(6), 1973.
//!
//! # Checking
//!
//! [`Instance::check_bridges`] proves the bridges exact, using nothing of the search. It
//! needs the [`chains`](Decomposition::chains), which split the edges that are not
//! bridges into trails. Each chain is closed or starts and ends at nodes that earlier
//! chains already join, so with those earlier edges it closes a trail, and every edge of
//! a closed trail lies on a cycle. Such an edge is no bridge. For the reported bridges,
//! the checker labels the components left by removing all of them, by breadth-first
//! search, and confirms that the bridges join those components as a forest. Then no
//! path avoids any one bridge, so each disconnects its ends.
//!
//! The chains are Schmidt's chain decomposition: in discovery order of each back edge's
//! upper end, the back edge followed by tree edges upwards until a node an earlier chain
//! passed. The decomposition's other uses in the paper are *Unverified* here.
//!
//! - J. M. Schmidt, A simple test on 2-vertex- and 2-edge-connectivity, Information
//!   Processing Letters 113(7), 2013.

mod check;

use std::convert::Infallible;
use std::ops::ControlFlow;

pub use check::{Instance, Violation};

use crate::{ArcId, DfsEvent, EdgeId, Graph, NodeId, dfs_visit};

/// The connectivity structure of a [`Graph`], from [`decompose`]. Per-edge arrays are
/// indexed by [`EdgeId`] and per-node arrays by [`NodeId`], and labels are numbered as
/// [the module](self#numbering) says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decomposition {
    /// The bridges, in ascending order.
    pub bridges: Vec<EdgeId>,
    /// The cut vertices, in ascending order.
    pub cut_vertices: Vec<NodeId>,
    /// The number of blocks.
    pub block_count: u32,
    /// Each edge's block, or `None` for a self-loop.
    pub block_labels: Vec<Option<u32>>,
    /// The number of 2-edge-connected components. An isolated node is one of its own.
    pub component_count: u32,
    /// Each node's 2-edge-connected component.
    pub component_labels: Vec<u32>,
    /// The block-cut tree, a forest with a node per block and per cut vertex. Node `b`
    /// below [`block_count`](Self::block_count) is block `b`, and node
    /// `block_count + i` is the `i`th of [`cut_vertices`](Self::cut_vertices). Each edge
    /// joins a cut vertex to a block that contains it, in order of cut vertex, and then
    /// of the cut vertex's arcs in [`Graph::arcs`] order. A node in no block, isolated
    /// but for self-loops, is not in the tree.
    pub block_cut_tree: Graph,
    /// Every edge that is not a bridge, once, split into trails that prove it lies on a
    /// cycle, as [the module](self#checking) says. Each chain lists its arcs in walking
    /// order, each starting where the one before it ends.
    pub chains: Vec<Vec<ArcId>>,
}

/// Finds the bridges, cut vertices, blocks, 2-edge-connected components and block-cut
/// tree of `graph`.
pub fn decompose(graph: &Graph) -> Decomposition {
    let mut search = LowPoints::new(graph);
    let roots = (0..graph.node_count()).map(NodeId::new);
    let ControlFlow::Continue(()) = dfs_visit(graph, roots, |event| search.record(graph, event));

    let block_names = names_by_first_use(search.block_labels.iter().flatten().copied(), search.block_count);
    let block_labels: Vec<Option<u32>> = (search.block_labels.iter())
        .map(|label| label.map(|label| block_names[label as usize]))
        .collect();
    let component_names = names_by_first_use(search.component_labels.iter().copied(), search.component_count);
    let component_labels = (search.component_labels.iter())
        .map(|&label| component_names[label as usize])
        .collect();
    let mut cut_vertices = search.cut_vertices;
    cut_vertices.sort_unstable();
    let block_cut_tree = block_cut_tree(graph, search.block_count, &block_labels, &cut_vertices);
    let chains = chains(graph, &search.ranks, &search.entries, search.back_arcs);
    Decomposition {
        bridges: (0..graph.edge_count())
            .map(EdgeId::new)
            .filter(|edge| search.is_bridge[edge.index()])
            .collect(),
        cut_vertices,
        block_count: search.block_count,
        block_labels,
        component_count: search.component_count,
        component_labels,
        block_cut_tree,
        chains,
    }
}

/// The state of Hopcroft and Tarjan's search, fed one [`DfsEvent`] at a time. Per-node
/// arrays are indexed by [`NodeId`], per-edge arrays by [`EdgeId`], and labels are
/// numbered in the order the search closes them.
struct LowPoints {
    /// How many nodes the search has discovered.
    discovered: u32,
    /// Each node's position in discovery order.
    ranks: Vec<u32>,
    /// Each node's low point: the lowest rank its subtree reaches by one back edge, or
    /// its own rank.
    lows: Vec<u32>,
    /// The tree arc that discovered each node, or `None` for a root.
    entries: Vec<Option<ArcId>>,
    /// How many of each node's children have subtrees that reach no higher than it.
    separated_children: Vec<u32>,
    /// The edges, other than self-loops, not yet in a closed block, in search order.
    open_edges: Vec<EdgeId>,
    /// The nodes not yet in a closed component, in discovery order.
    open_nodes: Vec<NodeId>,
    back_arcs: Vec<ArcId>,
    is_bridge: Vec<bool>,
    cut_vertices: Vec<NodeId>,
    block_count: u32,
    block_labels: Vec<Option<u32>>,
    component_count: u32,
    component_labels: Vec<u32>,
}

impl LowPoints {
    fn new(graph: &Graph) -> Self {
        let nodes = graph.node_count() as usize;
        let edges = graph.edge_count() as usize;
        Self {
            discovered: 0,
            ranks: vec![0; nodes],
            lows: vec![0; nodes],
            entries: vec![None; nodes],
            separated_children: vec![0; nodes],
            open_edges: Vec::new(),
            open_nodes: Vec::new(),
            back_arcs: Vec::new(),
            is_bridge: vec![false; edges],
            cut_vertices: Vec::new(),
            block_count: 0,
            block_labels: vec![None; edges],
            component_count: 0,
            component_labels: vec![0; nodes],
        }
    }

    fn record(&mut self, graph: &Graph, event: DfsEvent) -> ControlFlow<Infallible> {
        match event {
            DfsEvent::Discover(node) => {
                self.ranks[node.index()] = self.discovered;
                self.lows[node.index()] = self.discovered;
                self.discovered += 1;
                self.open_nodes.push(node);
            }
            DfsEvent::Tree(arc) => {
                self.entries[graph.head(arc).index()] = Some(arc);
                self.open_edges.push(arc.edge());
            }
            DfsEvent::Back(arc) => {
                self.back_arcs.push(arc);
                let (tail, head) = (graph.head(arc.rev()), graph.head(arc));
                if tail != head {
                    self.open_edges.push(arc.edge());
                    self.lows[tail.index()] = self.lows[tail.index()].min(self.ranks[head.index()]);
                }
            }
            DfsEvent::Forward(_) | DfsEvent::Cross(_) => {
                unreachable!("a search of a graph has no forward or cross arcs")
            }
            DfsEvent::Finish { node, entry: None } => {
                self.close_component(node);
                if self.separated_children[node.index()] >= 2 {
                    self.cut_vertices.push(node);
                }
            }
            DfsEvent::Finish { node, entry: Some(arc) } => self.finish_child(graph, node, arc),
        }
        ControlFlow::Continue(())
    }

    /// Passes the low point of `node`, entered by tree arc `entry`, to its parent, and
    /// closes the block and component that `node`'s subtree ends.
    fn finish_child(&mut self, graph: &Graph, node: NodeId, entry: ArcId) {
        let parent = graph.head(entry.rev());
        let (low, parent_rank) = (self.lows[node.index()], self.ranks[parent.index()]);
        self.lows[parent.index()] = self.lows[parent.index()].min(low);
        if low >= parent_rank {
            self.separated_children[parent.index()] += 1;
            self.close_block(entry.edge());
        }
        if low > parent_rank {
            self.is_bridge[entry.edge().index()] = true;
            self.close_component(node);
        }
        // A root separates every child, so it cuts only with two of them.
        if self.separated_children[node.index()] >= 1 {
            self.cut_vertices.push(node);
        }
    }

    /// Labels the open edges up to and including tree edge `entry` as a new block.
    fn close_block(&mut self, entry: EdgeId) {
        loop {
            let edge = self.open_edges.pop().expect("the entry edge is still open");
            self.block_labels[edge.index()] = Some(self.block_count);
            if edge == entry {
                break;
            }
        }
        self.block_count += 1;
    }

    /// Labels the open nodes from `top` on, which are its subtree, as a new component.
    fn close_component(&mut self, top: NodeId) {
        loop {
            let node = self.open_nodes.pop().expect("the top node is still open");
            self.component_labels[node.index()] = self.component_count;
            if node == top {
                break;
            }
        }
        self.component_count += 1;
    }
}

/// Returns the new name of each of `count` labels: the labels numbered from zero in order
/// of their first use in `labels`, which must use every label.
fn names_by_first_use(labels: impl Iterator<Item = u32>, count: u32) -> Vec<u32> {
    let mut names = vec![u32::MAX; count as usize];
    let mut named = 0;
    for label in labels {
        if names[label as usize] == u32::MAX {
            names[label as usize] = named;
            named += 1;
        }
    }
    names
}

/// Builds the block-cut tree, as [`Decomposition::block_cut_tree`] says, from each
/// edge's block and the cut vertices in ascending order.
fn block_cut_tree(graph: &Graph, block_count: u32, block_labels: &[Option<u32>], cut_vertices: &[NodeId]) -> Graph {
    // The last cut vertex joined to each block, to join each pair once.
    let mut last_joined: Vec<Option<u32>> = vec![None; block_count as usize];
    let mut ends = Vec::new();
    for (position, &cut_vertex) in (0..).zip(cut_vertices) {
        for &arc in graph.arcs(cut_vertex) {
            let Some(block) = block_labels[arc.edge().index()] else {
                continue;
            };
            if last_joined[block as usize].replace(position) != Some(position) {
                ends.push([NodeId::new(block), NodeId::new(block_count + position)]);
            }
        }
    }
    Graph::from_ends(block_count + cut_vertices.len() as u32, ends)
}

/// Splits the edges that are not bridges into Schmidt's chains, from the search's
/// `ranks`, tree `entries` and `back_arcs`, as [the module](self#checking) says.
fn chains(graph: &Graph, ranks: &[u32], entries: &[Option<ArcId>], mut back_arcs: Vec<ArcId>) -> Vec<Vec<ArcId>> {
    back_arcs.sort_by_key(|&arc| ranks[graph.head(arc).index()]);
    let mut is_passed = vec![false; ranks.len()];
    back_arcs
        .into_iter()
        .map(|back_arc| {
            // A back arc runs from a descendant up to an ancestor, so the chain walks
            // down it and then climbs tree edges back up.
            let start = graph.head(back_arc);
            is_passed[start.index()] = true;
            let mut chain = vec![back_arc.rev()];
            let mut node = graph.head(back_arc.rev());
            while !is_passed[node.index()] {
                is_passed[node.index()] = true;
                let entry = entries[node.index()].expect("the climb stops at the chain's start, above it");
                chain.push(entry.rev());
                node = graph.head(entry.rev());
            }
            chain
        })
        .collect()
}
