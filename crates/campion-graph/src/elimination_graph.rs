use crate::{Graph, NodeId, SimpleGraph};

/// The simple graph underneath a [`Graph`], from which nodes are eliminated one at a
/// time. Eliminating a node joins its remaining neighbours to each other with fill
/// edges, and removes it.
///
/// It keeps each remaining node's degree and fill count current. The fill count is the
/// number of pairs of the node's neighbours that are not joined, so the number of fill
/// edges that eliminating it would add. Elimination orders, such as the heuristics of
/// [`tree_decomposition`](crate::tree_decomposition), are built on it.
///
/// ```
/// use campion_graph::{EliminationGraph, Graph, NodeId};
///
/// // A path 0-1-2.
/// let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let mut remaining = EliminationGraph::new(&graph);
/// assert_eq!(remaining.fill_count(NodeId::new(1)), 1);
///
/// let step = remaining.eliminate(NodeId::new(1));
/// assert_eq!(step.fill_edges, [[NodeId::new(0), NodeId::new(2)]]);
/// assert_eq!(remaining.neighbours(NodeId::new(0)), [NodeId::new(2)]);
/// assert_eq!(remaining.degree(NodeId::new(0)), 1);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
///
/// Like [`SimpleGraph`], it ignores self-loops and counts parallel edges once. The
/// methods that take a node panic if the graph has no such node.
#[derive(Debug, Clone)]
pub struct EliminationGraph {
    /// The remaining neighbours of each node, in ascending order. An eliminated node has
    /// none.
    neighbours: Vec<Vec<NodeId>>,
    /// Per remaining node, the pairs of its neighbours that are not joined.
    fill_counts: Vec<u64>,
    eliminated: Vec<bool>,
}

/// What eliminating a node did, from [`EliminationGraph::eliminate`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EliminationStep {
    /// The node's remaining neighbours when it was eliminated, in ascending order. They
    /// are now joined to each other.
    pub neighbours: Vec<NodeId>,
    /// The fill edges that joined those neighbours, each with its lower node first, in
    /// ascending order.
    pub fill_edges: Vec<[NodeId; 2]>,
    /// The remaining nodes whose degree or fill count may have changed, in ascending
    /// order.
    pub updated: Vec<NodeId>,
}

impl EliminationGraph {
    /// Builds the simple graph underneath `graph` with no node eliminated, and counts each
    /// node's fill in time proportional to the sum of its squared degrees.
    pub fn new(graph: &Graph) -> Self {
        let simple = SimpleGraph::new(graph);
        let node_count = simple.node_count();
        let neighbours: Vec<Vec<NodeId>> = (0..node_count)
            .map(|node| simple.neighbours(NodeId::new(node)).to_vec())
            .collect();
        let mut remaining = Self {
            neighbours,
            fill_counts: Vec::new(),
            eliminated: vec![false; node_count as usize],
        };
        remaining.fill_counts = (0..node_count)
            .map(|node| remaining.unjoined_pairs(NodeId::new(node)))
            .collect();
        remaining
    }

    /// Returns the number of nodes, eliminated or not.
    pub fn node_count(&self) -> u32 {
        self.neighbours.len() as u32
    }

    pub fn is_eliminated(&self, node: NodeId) -> bool {
        self.eliminated[node.index()]
    }

    /// Returns the remaining neighbours of `node` in ascending order, none if it is
    /// eliminated.
    pub fn neighbours(&self, node: NodeId) -> &[NodeId] {
        &self.neighbours[node.index()]
    }

    /// Returns the number of remaining neighbours of `node`.
    pub fn degree(&self, node: NodeId) -> u32 {
        self.neighbours[node.index()].len() as u32
    }

    /// Returns the number of fill edges that eliminating `node` would add now, zero if it
    /// is eliminated.
    pub fn fill_count(&self, node: NodeId) -> u64 {
        self.fill_counts[node.index()]
    }

    /// Joins the remaining neighbours of `node` to each other and removes it, keeping the
    /// degrees and fill counts of the remaining nodes current.
    ///
    /// # Panics
    ///
    /// If `node` is already eliminated.
    pub fn eliminate(&mut self, node: NodeId) -> EliminationStep {
        assert!(!self.is_eliminated(node), "node {} is already eliminated", node.index());
        let neighbours = self.neighbours[node.index()].clone();
        let mut fill_edges = Vec::new();
        let mut updated = neighbours.clone();
        for (place, &first) in neighbours.iter().enumerate() {
            for &second in &neighbours[place + 1..] {
                if !self.is_joined(first, second) {
                    updated.extend(self.join(first, second));
                    fill_edges.push([first, second]);
                }
            }
        }
        self.remove(node);
        // The node itself is a common neighbour of every pair it joins.
        updated.retain(|&other| other != node);
        updated.sort_unstable();
        updated.dedup();
        EliminationStep {
            neighbours,
            fill_edges,
            updated,
        }
    }

    /// Joins two remaining nodes that are not joined, and returns their common
    /// neighbours, for which the pair is no longer missing.
    fn join(&mut self, first: NodeId, second: NodeId) -> Vec<NodeId> {
        let common = common_neighbours(self.neighbours(first), self.neighbours(second));
        // Each node gains a neighbour, unjoined to all of its neighbours but the common ones.
        for end in [first, second] {
            self.fill_counts[end.index()] += (self.neighbours(end).len() - common.len()) as u64;
        }
        for &other in &common {
            self.fill_counts[other.index()] -= 1;
        }
        insert_sorted(&mut self.neighbours[first.index()], second);
        insert_sorted(&mut self.neighbours[second.index()], first);
        common
    }

    /// Removes `node`, whose neighbours are joined to each other.
    fn remove(&mut self, node: NodeId) {
        let neighbours = std::mem::take(&mut self.neighbours[node.index()]);
        for &neighbour in &neighbours {
            let remaining = &mut self.neighbours[neighbour.index()];
            let place = remaining.binary_search(&node).expect("adjacency is symmetric");
            remaining.remove(place);
            // Of the neighbour's other neighbours, the other neighbours of `node` were
            // joined to it, and every other one formed a missing pair with it.
            let unjoined_to_node = remaining.len() + 1 - neighbours.len();
            self.fill_counts[neighbour.index()] -= unjoined_to_node as u64;
        }
        self.fill_counts[node.index()] = 0;
        self.eliminated[node.index()] = true;
    }

    fn unjoined_pairs(&self, node: NodeId) -> u64 {
        let neighbours = self.neighbours(node);
        let mut count = 0;
        for (place, &first) in neighbours.iter().enumerate() {
            let unjoined = neighbours[place + 1..]
                .iter()
                .filter(|&&second| !self.is_joined(first, second));
            count += unjoined.count() as u64;
        }
        count
    }

    fn is_joined(&self, first: NodeId, second: NodeId) -> bool {
        self.neighbours(first).binary_search(&second).is_ok()
    }
}

/// Returns the nodes in both ascending lists, in ascending order.
fn common_neighbours(first: &[NodeId], second: &[NodeId]) -> Vec<NodeId> {
    let (mut first, mut second) = (first.iter().peekable(), second.iter().peekable());
    let mut common = Vec::new();
    while let (Some(&&left), Some(&&right)) = (first.peek(), second.peek()) {
        match left.cmp(&right) {
            std::cmp::Ordering::Less => {
                first.next();
            }
            std::cmp::Ordering::Greater => {
                second.next();
            }
            std::cmp::Ordering::Equal => {
                common.push(left);
                first.next();
                second.next();
            }
        }
    }
    common
}

fn insert_sorted(nodes: &mut Vec<NodeId>, node: NodeId) {
    let place = nodes.binary_search(&node).expect_err("the nodes are not joined yet");
    nodes.insert(place, node);
}
