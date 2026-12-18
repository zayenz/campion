use std::collections::{BTreeSet, HashSet};

use crate::{Graph, NodeId, SimpleGraph};

/// The minor-min-width lower bound on the treewidth from [`minor_min_width`], with the
/// contractions that lead to a minor of that minimum degree, which
/// [`Instance::check_minor_min_width`](super::Instance::check_minor_min_width) replays.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MinorMinWidth {
    /// The largest minimum degree the search saw, at most the treewidth.
    pub bound: u32,
    /// Every contraction of the search, in order.
    pub contractions: Vec<Contraction>,
    /// How many of the first `contractions` lead to the minor whose nodes with any
    /// neighbour all have at least `bound` neighbours.
    pub step: usize,
}

/// The contraction of the edge between two nodes, which merges `node` into `into`: `into`
/// gains the neighbours of `node` and `node` is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contraction {
    pub node: NodeId,
    pub into: NodeId,
}

/// Returns the minor-min-width lower bound on the treewidth: it repeatedly contracts a
/// node of least degree into its neighbour of least degree, ties going to the lowest id,
/// and keeps the largest of those least degrees. A node with no neighbours is deleted
/// instead.
pub fn minor_min_width(graph: &Graph) -> MinorMinWidth {
    let mut minor = ContractionGraph::new(graph);
    let nodes = (0..graph.node_count()).map(NodeId::new);
    let mut degrees: Vec<u32> = nodes.clone().map(|node| minor.degree(node)).collect();
    let mut queue: BTreeSet<(u32, NodeId)> = nodes.map(|node| (degrees[node.index()], node)).collect();
    let mut found = MinorMinWidth::default();
    while let Some((degree, node)) = queue.pop_first() {
        if degree == 0 {
            continue;
        }
        if degree > found.bound {
            found.bound = degree;
            found.step = found.contractions.len();
        }
        let into = minor.least_degree_neighbour(node);
        for changed in minor.contract(node, into) {
            let entry = &mut degrees[changed.index()];
            queue.remove(&(*entry, changed));
            *entry = minor.degree(changed);
            queue.insert((*entry, changed));
        }
        found.contractions.push(Contraction { node, into });
    }
    found
}

/// The simple graph underneath a [`Graph`], in which nodes are contracted into their
/// neighbours. It keeps only adjacency, so a contraction costs time in proportion to the
/// contracted node's degree.
struct ContractionGraph {
    /// The neighbours of each node, none once it is contracted.
    neighbours: Vec<HashSet<NodeId>>,
}

impl ContractionGraph {
    fn new(graph: &Graph) -> Self {
        let simple = SimpleGraph::new(graph);
        let neighbours = (0..simple.node_count())
            .map(|node| simple.neighbours(NodeId::new(node)).iter().copied().collect())
            .collect();
        Self { neighbours }
    }

    fn degree(&self, node: NodeId) -> u32 {
        self.neighbours[node.index()].len() as u32
    }

    /// Returns the neighbour of `node` with the fewest neighbours, the lowest id of those.
    fn least_degree_neighbour(&self, node: NodeId) -> NodeId {
        self.neighbours[node.index()]
            .iter()
            .copied()
            .min_by_key(|&neighbour| (self.degree(neighbour), neighbour))
            .expect("a contracted node has a neighbour")
    }

    /// Merges `node` into its neighbour `into`, and returns the former neighbours of
    /// `node`, which are the nodes whose degree may have changed.
    fn contract(&mut self, node: NodeId, into: NodeId) -> Vec<NodeId> {
        let neighbours: Vec<NodeId> = std::mem::take(&mut self.neighbours[node.index()]).into_iter().collect();
        for &neighbour in &neighbours {
            self.neighbours[neighbour.index()].remove(&node);
        }
        for &neighbour in neighbours.iter().filter(|&&neighbour| neighbour != into) {
            if self.neighbours[into.index()].insert(neighbour) {
                self.neighbours[neighbour.index()].insert(into);
            }
        }
        neighbours
    }
}
