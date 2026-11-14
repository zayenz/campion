use crate::{ArcId, Digraph, EdgeId, Graph, NodeId};

/// The simple graph underneath a [`Graph`]: each node's distinct neighbours, without
/// self-loops, in ascending order.
///
/// This is the multigraph semantics of the network measures, as in NetworkX:
///
/// - a self-loop is dropped, so it adds nothing to a degree;
/// - parallel edges between two nodes give one neighbour entry, so they count once;
/// - each entry keeps the ids of the input edges it stands for, in ascending order,
///   so that a weighted measure can take the cheapest of them.
///
/// Sorted neighbour lists let a measure intersect two of them in linear time.
///
/// ```
/// use campion_graph::{EdgeId, Graph, NodeId, SimpleGraph};
///
/// // A parallel pair between 0 and 1, and a self-loop at 1.
/// let graph = Graph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 1, 1])?;
/// let simple = SimpleGraph::new(&graph);
///
/// assert_eq!(simple.neighbours(NodeId::new(1)), [NodeId::new(0), NodeId::new(2)]);
/// assert_eq!(simple.parallel_edges(NodeId::new(1), 0), [EdgeId::new(0), EdgeId::new(1)]);
/// assert_eq!(simple.edge_count(), 2);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
///
/// The methods that take a node panic if the graph has no such node, and
/// [`parallel_edges`](Self::parallel_edges) panics if the node has no such neighbour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleGraph {
    adjacency: SimpleAdjacency,
    input_edge_count: u32,
}

impl SimpleGraph {
    /// Builds the simple graph underneath `graph`, in time linear in its size.
    pub fn new(graph: &Graph) -> Self {
        let segments = (0..graph.node_count()).map(|node| {
            let node = NodeId::new(node);
            (node, graph.arcs(node))
        });
        Self {
            adjacency: SimpleAdjacency::new(segments, |arc| graph.head(arc)),
            input_edge_count: graph.edge_count(),
        }
    }

    /// Builds the simple graph underneath `graph` with each edge's direction forgotten:
    /// two nodes are neighbours when an edge runs either way between them, and opposite
    /// edges count once. The parallel edges of an entry are the digraph's edge ids.
    pub fn underlying(graph: &Digraph) -> Self {
        Self::new(&Graph::from_ends(graph.node_count(), graph.edges().to_vec()))
    }

    /// Returns the number of nodes, which is that of the input graph.
    pub fn node_count(&self) -> u32 {
        self.adjacency.segment_count()
    }

    /// Returns the number of distinct pairs of adjacent nodes.
    pub fn edge_count(&self) -> u32 {
        self.adjacency.entry_count() / 2
    }

    /// Returns the number of edges of the input graph, self-loops and parallel edges
    /// included, so that a measure can give a result for each of them.
    pub fn input_edge_count(&self) -> u32 {
        self.input_edge_count
    }

    /// Returns the distinct neighbours of `node` other than itself, in ascending order.
    pub fn neighbours(&self, node: NodeId) -> &[NodeId] {
        self.adjacency.neighbours(node)
    }

    /// Returns the number of distinct neighbours of `node` other than itself.
    pub fn degree(&self, node: NodeId) -> u32 {
        self.neighbours(node).len() as u32
    }

    /// Returns the ids of the input edges that join `node` to `neighbours(node)[index]`,
    /// in ascending order. There is at least one.
    pub fn parallel_edges(&self, node: NodeId, index: usize) -> &[EdgeId] {
        self.adjacency.parallel_edges(node, index)
    }
}

/// The simple digraph underneath a [`Digraph`]: each node's distinct successors and
/// predecessors, without self-loops, in ascending order.
///
/// It has the semantics of [`SimpleGraph`], for each direction: a self-loop is dropped,
/// parallel edges from one node to another give one entry, and each entry keeps the ids
/// of its input edges in ascending order. Two opposite edges give two entries, one in
/// each direction.
///
/// The methods that take a node panic if the graph has no such node, and those that
/// take an index panic if the node has no such neighbour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleDigraph {
    outgoing: SimpleAdjacency,
    incoming: SimpleAdjacency,
}

impl SimpleDigraph {
    /// Builds the simple digraph underneath `graph`, in time linear in its size.
    pub fn new(graph: &Digraph) -> Self {
        let head = |arc| graph.head(arc);
        let nodes = || (0..graph.node_count()).map(NodeId::new);
        Self {
            outgoing: SimpleAdjacency::new(nodes().map(|node| (node, graph.out_arcs(node))), head),
            incoming: SimpleAdjacency::new(nodes().map(|node| (node, graph.in_arcs(node))), head),
        }
    }

    /// Returns the number of nodes, which is that of the input graph.
    pub fn node_count(&self) -> u32 {
        self.outgoing.segment_count()
    }

    /// Returns the number of distinct ordered pairs of a node and its successor.
    pub fn edge_count(&self) -> u32 {
        self.outgoing.entry_count()
    }

    /// Returns the distinct heads of the edges leaving `node`, other than itself, in
    /// ascending order.
    pub fn out_neighbours(&self, node: NodeId) -> &[NodeId] {
        self.outgoing.neighbours(node)
    }

    /// Returns the distinct tails of the edges entering `node`, other than itself, in
    /// ascending order.
    pub fn in_neighbours(&self, node: NodeId) -> &[NodeId] {
        self.incoming.neighbours(node)
    }

    /// Returns the number of [`out_neighbours`](Self::out_neighbours) of `node`.
    pub fn out_degree(&self, node: NodeId) -> u32 {
        self.out_neighbours(node).len() as u32
    }

    /// Returns the number of [`in_neighbours`](Self::in_neighbours) of `node`.
    pub fn in_degree(&self, node: NodeId) -> u32 {
        self.in_neighbours(node).len() as u32
    }

    /// Returns the ids of the input edges from `node` to `out_neighbours(node)[index]`,
    /// in ascending order. There is at least one.
    pub fn out_parallel_edges(&self, node: NodeId, index: usize) -> &[EdgeId] {
        self.outgoing.parallel_edges(node, index)
    }

    /// Returns the ids of the input edges from `in_neighbours(node)[index]` to `node`,
    /// in ascending order. There is at least one.
    pub fn in_parallel_edges(&self, node: NodeId, index: usize) -> &[EdgeId] {
        self.incoming.parallel_edges(node, index)
    }
}

/// Deduplicated neighbour lists, one segment per node, each in ascending order, with
/// the input edges of each entry.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SimpleAdjacency {
    /// The entries of node `v` are at positions `offsets[v]..offsets[v + 1]`.
    offsets: Vec<u32>,
    /// The neighbour of each entry.
    neighbours: Vec<NodeId>,
    /// The edges of entry `i` are `edges[edge_offsets[i]..edge_offsets[i + 1]]`.
    edge_offsets: Vec<u32>,
    edges: Vec<EdgeId>,
}

impl SimpleAdjacency {
    /// Collapses each node's arcs into entries. The arcs of a segment leave its node and
    /// come sorted by head, then arc id, as [`Graph::arcs`] gives them, so arcs to one
    /// neighbour are adjacent, and their edges ascend. `head` gives an arc's head.
    ///
    /// No two arcs of a segment belong to one edge, unless it is a self-loop, so an
    /// entry lists each edge once.
    fn new<'a>(segments: impl Iterator<Item = (NodeId, &'a [ArcId])>, head: impl Fn(ArcId) -> NodeId) -> Self {
        let mut adjacency = Self {
            offsets: vec![0],
            neighbours: Vec::new(),
            edge_offsets: Vec::new(),
            edges: Vec::new(),
        };
        for (node, arcs) in segments {
            let first_entry = adjacency.neighbours.len();
            for &arc in arcs {
                let neighbour = head(arc);
                if neighbour == node {
                    continue;
                }
                if adjacency.neighbours[first_entry..].last() != Some(&neighbour) {
                    adjacency.neighbours.push(neighbour);
                    adjacency.edge_offsets.push(adjacency.edges.len() as u32);
                }
                adjacency.edges.push(arc.edge());
            }
            adjacency.offsets.push(adjacency.neighbours.len() as u32);
        }
        adjacency.edge_offsets.push(adjacency.edges.len() as u32);
        adjacency
    }

    fn segment_count(&self) -> u32 {
        (self.offsets.len() - 1) as u32
    }

    fn entry_count(&self) -> u32 {
        self.neighbours.len() as u32
    }

    fn neighbours(&self, node: NodeId) -> &[NodeId] {
        &self.neighbours[self.offsets[node.index()] as usize..self.offsets[node.index() + 1] as usize]
    }

    fn parallel_edges(&self, node: NodeId, index: usize) -> &[EdgeId] {
        let degree = self.neighbours(node).len();
        assert!(
            index < degree,
            "index {index} is outside the {degree} neighbours of node {}",
            node.index()
        );
        let entry = self.offsets[node.index()] as usize + index;
        &self.edges[self.edge_offsets[entry] as usize..self.edge_offsets[entry + 1] as usize]
    }
}
