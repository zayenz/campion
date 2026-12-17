use crate::{Graph, NodeId};

/// An undirected simple graph that stores one adjacency bitset row per node, for
/// algorithms that intersect neighbourhoods, such as branch-and-bound clique search.
///
/// Built from a [`Graph`], it keeps only whether two nodes are adjacent: parallel edges
/// collapse into one adjacency and self-loops drop out, so no node is its own neighbour.
///
/// A row is a slice of [`words_per_row`](Self::words_per_row) `u64` words, with node `v`
/// at bit `v % 64` of word `v / 64`. Bits from the node count up are always clear. The
/// methods that take a set of nodes expect it in the same layout, and panic if its length
/// differs. The rows take n² bits for n nodes, so this suits graphs of up to some ten
/// thousand nodes.
///
/// The methods that take a node panic if the graph has no such node.
///
/// ```
/// use campion_graph::{BitGraph, Graph, NodeId};
///
/// // A triangle 0, 1, 2 with a pendant node 3, a parallel edge and a self-loop.
/// let graph = Graph::from_edges(4, &[0, 1, 2, 2, 1, 3], &[1, 2, 0, 3, 0, 3])?;
/// let bits = BitGraph::from(&graph);
///
/// assert_eq!(bits.degree(NodeId::new(0)), 2);
/// assert!(!bits.is_adjacent(NodeId::new(3), NodeId::new(3)));
///
/// // The candidates that stay after choosing 0, then 1.
/// let mut candidates = vec![0b1111];
/// bits.retain_neighbours(NodeId::new(0), &mut candidates);
/// bits.retain_neighbours(NodeId::new(1), &mut candidates);
/// assert_eq!(candidates, [0b0100]);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitGraph {
    node_count: u32,
    words_per_row: usize,
    /// The rows one after another, row `v` holding the neighbours of node `v`.
    rows: Vec<u64>,
}

impl From<&Graph> for BitGraph {
    fn from(graph: &Graph) -> Self {
        let mut bits = Self::empty(graph.node_count());
        for &[a, b] in graph.edges() {
            if a != b {
                bits.connect(a.index(), b.index());
            }
        }
        bits
    }
}

impl BitGraph {
    pub fn node_count(&self) -> u32 {
        self.node_count
    }

    /// Returns the number of words in a row, and so in any set of nodes passed in.
    pub fn words_per_row(&self) -> usize {
        self.words_per_row
    }

    /// Returns the neighbours of `node` as a row of bits.
    pub fn neighbourhood(&self, node: NodeId) -> &[u64] {
        self.row(node.index())
    }

    pub fn is_adjacent(&self, a: NodeId, b: NodeId) -> bool {
        self.confirm_exists(b.index());
        contains(self.neighbourhood(a), b.index())
    }

    /// Returns the number of neighbours of `node`.
    pub fn degree(&self, node: NodeId) -> u32 {
        self.neighbourhood(node).iter().map(|word| word.count_ones()).sum()
    }

    /// Returns the number of neighbours of `node` in `set`.
    pub fn degree_in(&self, node: NodeId, set: &[u64]) -> u32 {
        self.confirm_fits(set);
        self.neighbourhood(node)
            .iter()
            .zip(set)
            .map(|(neighbours, members)| (neighbours & members).count_ones())
            .sum()
    }

    /// Removes from `set` every node not adjacent to `node`, leaving their intersection.
    pub fn retain_neighbours(&self, node: NodeId, set: &mut [u64]) {
        self.confirm_fits(set);
        for (members, neighbours) in set.iter_mut().zip(self.neighbourhood(node)) {
            *members &= neighbours;
        }
    }

    /// Builds the bit matrix of the subgraph induced by `nodes`, in that
    /// order, without allocating rows for the other nodes. Panics if a node
    /// repeats or does not belong to `graph`.
    pub fn from_induced(graph: &Graph, nodes: &[NodeId]) -> Self {
        let mut positions = vec![None; graph.node_count() as usize];
        for (index, node) in nodes.iter().enumerate() {
            assert!(positions[node.index()].replace(index).is_none(), "repeated node");
        }
        let count = u32::try_from(nodes.len()).expect("the nodes are distinct");
        let mut bits = Self::empty(count);
        for &[a, b] in graph.edges() {
            if a != b
                && let (Some(i), Some(j)) = (positions[a.index()], positions[b.index()])
            {
                bits.connect(i, j);
            }
        }
        bits
    }

    /// Returns the subgraph induced by `nodes`, in which node `i` is `nodes[i]`.
    ///
    /// The order of `nodes` numbers the subgraph, so this also relabels a graph. Panics
    /// if a node repeats or does not exist.
    pub fn induced(&self, nodes: &[NodeId]) -> InducedSubgraph {
        let mut chosen = vec![false; self.node_count as usize];
        for node in nodes {
            assert!(
                !chosen[node.index()],
                "node {} repeats in an induced subgraph",
                node.index()
            );
            chosen[node.index()] = true;
        }

        let count = u32::try_from(nodes.len()).expect("distinct nodes number no more than the graph's");
        let mut graph = Self::empty(count);
        for (i, &a) in nodes.iter().enumerate() {
            for (j, &b) in nodes.iter().enumerate().skip(i + 1) {
                if self.is_adjacent(a, b) {
                    graph.connect(i, j);
                }
            }
        }
        InducedSubgraph {
            graph,
            originals: nodes.to_vec(),
        }
    }

    /// Returns the graph on the same nodes in which two different nodes are adjacent
    /// exactly when they are not adjacent here.
    pub fn complement(&self) -> Self {
        let mut complement = self.clone();
        let tail = tail_mask(self.node_count);
        for node in 0..self.node_count as usize {
            let row = complement.row_mut(node);
            for word in row.iter_mut() {
                *word = !*word;
            }
            if let Some(last) = row.last_mut() {
                *last &= tail;
            }
            clear(row, node);
        }
        complement
    }

    /// Creates a graph of `node_count` nodes and no edges.
    fn empty(node_count: u32) -> Self {
        let words_per_row = node_count.div_ceil(u64::BITS) as usize;
        Self {
            node_count,
            words_per_row,
            rows: vec![0; words_per_row * node_count as usize],
        }
    }

    /// Makes nodes `a` and `b` adjacent.
    fn connect(&mut self, a: usize, b: usize) {
        set(self.row_mut(a), b);
        set(self.row_mut(b), a);
    }

    fn row(&self, node: usize) -> &[u64] {
        self.confirm_exists(node);
        &self.rows[node * self.words_per_row..][..self.words_per_row]
    }

    fn row_mut(&mut self, node: usize) -> &mut [u64] {
        &mut self.rows[node * self.words_per_row..][..self.words_per_row]
    }

    fn confirm_exists(&self, node: usize) {
        assert!(
            node < self.node_count as usize,
            "node {node} is outside a graph of {}",
            self.node_count
        );
    }

    fn confirm_fits(&self, set: &[u64]) {
        assert_eq!(
            set.len(),
            self.words_per_row,
            "a set of nodes needs one word per 64 nodes"
        );
    }
}

/// A subgraph of a [`BitGraph`], from [`BitGraph::induced`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InducedSubgraph {
    pub graph: BitGraph,
    /// Each subgraph node's id in the graph it came from, indexed by the subgraph's
    /// [`NodeId`].
    pub originals: Vec<NodeId>,
}

fn contains(row: &[u64], node: usize) -> bool {
    row[node / 64] & (1 << (node % 64)) != 0
}

fn set(row: &mut [u64], node: usize) {
    row[node / 64] |= 1 << (node % 64);
}

fn clear(row: &mut [u64], node: usize) {
    row[node / 64] &= !(1 << (node % 64));
}

/// Returns the bits of a row's last word that stand for nodes of a graph of `node_count`
/// nodes.
fn tail_mask(node_count: u32) -> u64 {
    match node_count % u64::BITS {
        0 => u64::MAX,
        used => (1 << used) - 1,
    }
}
