use crate::builder::GraphBuilder;
use crate::layout::Layout;
use crate::{ArcId, EdgeId, GraphError, NodeId};

/// An immutable undirected multigraph.
///
/// The methods that take an id panic if the graph has no such node, edge or
/// arc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Graph {
    layout: Layout,
}

impl Graph {
    /// Builds a graph with `node_count` nodes and one edge per position of
    /// `sources` and `targets`, in that order. Edge `e` keeps its ends as given.
    pub fn from_edges(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Self, GraphError> {
        Ok(GraphBuilder::from_arrays(node_count, sources, targets)?.build())
    }

    pub(crate) fn from_ends(node_count: u32, ends: Vec<[NodeId; 2]>) -> Self {
        let layout = Layout::new(node_count, ends, node_count as usize, |tail, _| tail.index());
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

    /// Returns the two ends of `edge`, in input order.
    pub fn ends(&self, edge: EdgeId) -> [NodeId; 2] {
        self.layout.ends(edge)
    }

    /// Returns the ends of every edge, indexed by [`EdgeId`].
    pub fn edges(&self) -> &[[NodeId; 2]] {
        self.layout.edges()
    }

    /// Returns the node `arc` points to.
    pub fn head(&self, arc: ArcId) -> NodeId {
        self.layout.head(arc)
    }

    /// Returns the head of each of `node`'s [`arcs`](Self::arcs), in the same
    /// order. A neighbour appears once per arc.
    pub fn neighbours(&self, node: NodeId) -> &[NodeId] {
        self.layout.heads(node.index()..node.index() + 1)
    }

    /// Returns the arcs leaving `node`, sorted by head, then arc id. A
    /// self-loop gives `node` both of its arcs.
    pub fn arcs(&self, node: NodeId) -> &[ArcId] {
        self.layout.arcs(node.index()..node.index() + 1)
    }
}
