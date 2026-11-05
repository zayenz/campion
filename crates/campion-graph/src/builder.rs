use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{Digraph, EdgeId, Graph, NodeId};

/// The most edges a graph can have, so that every arc id fits in a `u32`.
pub(crate) const MAX_EDGES: usize = (u32::MAX / 2) as usize;

/// Builds a [`Graph`] or a [`Digraph`] one edge at a time, checking each edge
/// as it arrives.
///
/// ```
/// use campion_graph::{EdgeId, GraphBuilder, NodeId};
///
/// let mut builder = GraphBuilder::new();
/// let first = builder.add_nodes(2)?;
/// let edge = builder.add_edge(first, NodeId::new(1))?;
/// let graph = builder.build();
///
/// assert_eq!(edge, EdgeId::new(0));
/// assert_eq!(graph.ends(edge), [first, NodeId::new(1)]);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct GraphBuilder {
    node_count: u32,
    ends: Vec<[NodeId; 2]>,
}

impl GraphBuilder {
    /// Creates a builder with no nodes or edges.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn from_arrays(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Self, GraphError> {
        if sources.len() != targets.len() {
            return Err(GraphError::EndpointCounts {
                sources: sources.len(),
                targets: targets.len(),
            });
        }
        let mut builder = Self {
            node_count,
            ends: Vec::with_capacity(sources.len()),
        };
        for (&source, &target) in sources.iter().zip(targets) {
            builder.add_edge(NodeId::new(source), NodeId::new(target))?;
        }
        Ok(builder)
    }

    /// Adds `count` nodes with consecutive ids and returns the first of those
    /// ids.
    pub fn add_nodes(&mut self, count: u32) -> Result<NodeId, GraphError> {
        let first = self.node_count;
        self.node_count = first.checked_add(count).ok_or(GraphError::TooManyNodes)?;
        Ok(NodeId::new(first))
    }

    /// Adds an edge between two existing nodes and returns its id. For a
    /// [`Digraph`] it runs from `source` to `target`.
    pub fn add_edge(&mut self, source: NodeId, target: NodeId) -> Result<EdgeId, GraphError> {
        if self.ends.len() == MAX_EDGES {
            return Err(GraphError::TooManyEdges);
        }
        let edge = EdgeId::new(self.ends.len() as u32);
        for node in [source, target] {
            if node.index() >= self.node_count as usize {
                return Err(GraphError::UnknownNode { edge, node });
            }
        }
        self.ends.push([source, target]);
        Ok(edge)
    }

    /// Finishes an undirected graph.
    pub fn build(self) -> Graph {
        Graph::from_ends(self.node_count, self.ends)
    }

    /// Finishes a directed graph.
    pub fn build_digraph(self) -> Digraph {
        Digraph::from_ends(self.node_count, self.ends)
    }
}

/// The reason a graph could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphError {
    /// An end of `edge` is not a node of the graph.
    UnknownNode { edge: EdgeId, node: NodeId },
    /// The endpoint arrays have different lengths.
    EndpointCounts { sources: usize, targets: usize },
    /// The node count does not fit in a `u32`.
    TooManyNodes,
    /// There are more edges than arc ids can number.
    TooManyEdges,
}

impl Display for GraphError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode { edge, node } => {
                write!(formatter, "edge {} ends at unknown node {}", edge.index(), node.index())
            }
            Self::EndpointCounts { sources, targets } => {
                write!(formatter, "{sources} sources do not pair up with {targets} targets")
            }
            Self::TooManyNodes => write!(formatter, "the node count does not fit in 32 bits"),
            Self::TooManyEdges => write!(formatter, "a graph can have at most {MAX_EDGES} edges"),
        }
    }
}

impl Error for GraphError {}
