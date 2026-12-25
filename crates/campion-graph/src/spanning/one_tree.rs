use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use super::{Forest, ForestError, Instance, forest_of};
use crate::{EdgeId, Graph, NodeId, UnionFind};

/// A minimum 1-tree.
#[derive(Debug, Clone, PartialEq)]
pub struct OneTree<C> {
    /// The 1-tree's edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`.
    pub weight: C,
}

/// Finds a minimum 1-tree of `graph` for `special`: a minimum spanning tree of the
/// other nodes, by Kruskal's algorithm, plus the two cheapest edges at `special`.
/// Its weight is the Held-Karp lower bound on a tour, because removing `special`
/// from a tour leaves a spanning path of the others.
///
/// Weights follow the [module documentation](super): infinite edges and self-loops
/// are absent, and ties go by (cost, edge id). The two edges at `special` may be
/// parallel, so a graph of two nodes has a 1-tree when they share two edges.
///
/// This takes O(m log m) time for m edges.
///
/// ```
/// use campion_graph::spanning::minimum_one_tree;
/// use campion_graph::{EdgeId, Graph, NodeId};
///
/// // A square 0-1-2-3 with the diagonal 1-3.
/// let graph = Graph::from_edges(4, &[0, 1, 2, 3, 1], &[1, 2, 3, 0, 3])?;
///
/// let one_tree = minimum_one_tree(&graph, &[1_i64, 5, 5, 2, 1], NodeId::new(0))?;
///
/// assert_eq!(one_tree.edges, [EdgeId::new(0), EdgeId::new(1), EdgeId::new(3), EdgeId::new(4)]);
/// assert_eq!(one_tree.weight, 9);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_one_tree<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
    special: NodeId,
) -> Result<OneTree<C>, OneTreeError> {
    let instance = Instance::new(graph, weights)?;
    let node_count = graph.node_count() as usize;
    if special.index() >= node_count {
        return Err(OneTreeError::UnknownNode { node: special });
    }
    let mut edges = instance.candidates();
    edges.sort_unstable_by(|&first, &second| instance.edge_order(first, second));

    let mut sets = UnionFind::new(graph.node_count());
    let mut special_edges = 0;
    edges.retain(|&edge| {
        let [first, second] = graph.ends(edge);
        if first == special || second == special {
            special_edges += 1;
            special_edges <= 2
        } else {
            sets.union(first, second)
        }
    });
    if special_edges < 2 {
        return Err(OneTreeError::TooFewSpecialEdges);
    }
    // A tree of the other nodes has two edges fewer than the graph has nodes.
    if edges.len() != node_count {
        return Err(OneTreeError::Disconnected);
    }
    let Forest { edges, weight } = forest_of(edges, weights)?;
    Ok(OneTree { edges, weight })
}

/// The reason a 1-tree could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OneTreeError {
    /// The weights are refused, or the total overflows, as for a forest.
    Invalid(ForestError),
    /// The special node is not a node of the graph.
    UnknownNode { node: NodeId },
    /// The special node has fewer than two edges that are neither infinite nor
    /// self-loops.
    TooFewSpecialEdges,
    /// The finite edges between the other nodes do not connect them.
    Disconnected,
}

impl From<ForestError> for OneTreeError {
    fn from(error: ForestError) -> Self {
        Self::Invalid(error)
    }
}

impl Display for OneTreeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => write!(formatter, "{error}"),
            Self::UnknownNode { node } => write!(formatter, "node {} is not in the graph", node.index()),
            Self::TooFewSpecialEdges => write!(formatter, "the special node has fewer than two usable edges"),
            Self::Disconnected => write!(formatter, "the nodes other than the special one are not connected"),
        }
    }
}

impl Error for OneTreeError {}
