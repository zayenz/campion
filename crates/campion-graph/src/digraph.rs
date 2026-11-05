use std::ops::Range;

use crate::builder::GraphBuilder;
use crate::layout::Layout;
use crate::{ArcId, EdgeId, GraphError, NodeId};

/// An immutable directed multigraph.
///
/// Edge `e` runs from `ends(e)[0]` to `ends(e)[1]`, along its forward arc. Its
/// backward arc leaves the edge's target and points against the edge, so
/// [`in_arcs`](Self::in_arcs) walks the graph in reverse.
///
/// The methods that take an id panic if the graph has no such node, edge or
/// arc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digraph {
    layout: Layout,
}

impl Digraph {
    /// Builds a graph with `node_count` nodes and one edge per position of
    /// `sources` and `targets`, in that order.
    pub fn from_edges(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Self, GraphError> {
        Ok(GraphBuilder::from_arrays(node_count, sources, targets)?.build_digraph())
    }

    pub(crate) fn from_ends(node_count: u32, ends: Vec<[NodeId; 2]>) -> Self {
        let layout = Layout::new(node_count, ends, 2 * node_count as usize, |tail, arc| {
            2 * tail.index() + usize::from(!arc.is_forward())
        });
        Self { layout }
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> u32 {
        self.layout.node_count()
    }

    /// Returns the number of edges.
    pub fn edge_count(&self) -> u32 {
        self.layout.edge_count()
    }

    /// Returns the source and target of `edge`.
    pub fn ends(&self, edge: EdgeId) -> [NodeId; 2] {
        self.layout.ends(edge)
    }

    /// Returns the source and target of every edge, indexed by [`EdgeId`].
    pub fn edges(&self) -> &[[NodeId; 2]] {
        self.layout.edges()
    }

    /// Returns the node `arc` points to.
    pub fn head(&self, arc: ArcId) -> NodeId {
        self.layout.head(arc)
    }

    /// Returns the head of each of `node`'s [`out_arcs`](Self::out_arcs), in
    /// the same order. A neighbour appears once per arc.
    pub fn out_neighbours(&self, node: NodeId) -> &[NodeId] {
        self.layout.heads(out_segment(node))
    }

    /// Returns the forward arcs of the edges leaving `node`, sorted by head,
    /// then arc id.
    pub fn out_arcs(&self, node: NodeId) -> &[ArcId] {
        self.layout.arcs(out_segment(node))
    }

    /// Returns the backward arcs of the edges entering `node`, sorted by head,
    /// then arc id. Each one leaves `node`, and its head is an edge's source.
    pub fn in_arcs(&self, node: NodeId) -> &[ArcId] {
        self.layout.arcs(in_segment(node))
    }

    /// Returns [`out_arcs`](Self::out_arcs) followed by
    /// [`in_arcs`](Self::in_arcs). Each part is sorted, but the whole is not.
    pub fn all_arcs(&self, node: NodeId) -> &[ArcId] {
        self.layout.arcs(out_segment(node).start..in_segment(node).end)
    }
}

fn out_segment(node: NodeId) -> Range<usize> {
    2 * node.index()..2 * node.index() + 1
}

fn in_segment(node: NodeId) -> Range<usize> {
    2 * node.index() + 1..2 * node.index() + 2
}
