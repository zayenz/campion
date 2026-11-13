use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::TreeDecomposition;
use crate::{Graph, NodeId};

/// A [`Graph`] as a model, to check tree decompositions against. As
/// [the module](super#checking) says, it uses nothing of the heuristics.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `decomposition` is a tree decomposition of the graph: its bags hold
    /// distinct nodes of the graph, its edges form a tree on the bags, every node is in
    /// some bag, both ends of every edge other than a self-loop share some bag, and the
    /// bags that hold any one node are connected in the tree.
    ///
    /// A node's bags are connected exactly when the tree has one edge fewer between them
    /// than there are of them, because any set of bags in a tree spans a forest.
    pub fn check_tree_decomposition(&self, decomposition: &TreeDecomposition) -> Result<(), Violation> {
        let bags = self.sorted_bags(&decomposition.bags)?;
        check_tree(bags.len(), &decomposition.edges)?;
        let holders = self.holders(&bags);
        self.check_coverage(&holders)?;
        check_connected_holders(&bags, &decomposition.edges, &holders)
    }

    /// Confirms that every node has a bag in `holders`, and that both ends of every edge
    /// other than a self-loop share one.
    fn check_coverage(&self, holders: &[Vec<usize>]) -> Result<(), Violation> {
        if let Some(node) = holders.iter().position(Vec::is_empty) {
            return Err(Violation::MissingNode {
                node: NodeId::new(node as u32),
            });
        }
        for &[first, second] in self.graph.edges() {
            if first != second && !shares_any(&holders[first.index()], &holders[second.index()]) {
                return Err(Violation::UncoveredEdge { first, second });
            }
        }
        Ok(())
    }

    /// Returns each bag in ascending order, which must hold distinct nodes of the graph.
    fn sorted_bags(&self, bags: &[Vec<NodeId>]) -> Result<Vec<Vec<NodeId>>, Violation> {
        bags.iter()
            .enumerate()
            .map(|(bag, nodes)| {
                let mut sorted = nodes.clone();
                sorted.sort_unstable();
                if let Some(&node) = sorted
                    .iter()
                    .find(|node| node.index() >= self.graph.node_count() as usize)
                {
                    return Err(Violation::UnknownNode { node });
                }
                if let Some(pair) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
                    return Err(Violation::RepeatedNode { bag, node: pair[0] });
                }
                Ok(sorted)
            })
            .collect()
    }

    /// Returns per node of the graph the bags that hold it, in ascending order.
    fn holders(&self, bags: &[Vec<NodeId>]) -> Vec<Vec<usize>> {
        let mut holders = vec![Vec::new(); self.graph.node_count() as usize];
        for (bag, nodes) in bags.iter().enumerate() {
            for node in nodes {
                holders[node.index()].push(bag);
            }
        }
        holders
    }
}

/// Confirms that `edges` join existing bags and form a tree on `bag_count` bags: one edge
/// fewer than there are bags, and every bag reached from the first.
fn check_tree(bag_count: usize, edges: &[[usize; 2]]) -> Result<(), Violation> {
    if let Some(&bag) = edges.iter().flatten().find(|&&bag| bag >= bag_count) {
        return Err(Violation::UnknownBag { bag });
    }
    if edges.len() + 1 != bag_count.max(1) {
        return Err(Violation::EdgeCount {
            bags: bag_count,
            edges: edges.len(),
        });
    }
    let mut adjacent = vec![Vec::new(); bag_count];
    for &[first, second] in edges {
        adjacent[first].push(second);
        adjacent[second].push(first);
    }
    let mut reached = vec![false; bag_count];
    let mut pending: Vec<usize> = (0..bag_count.min(1)).collect();
    while let Some(bag) = pending.pop() {
        if !std::mem::replace(&mut reached[bag], true) {
            pending.extend(&adjacent[bag]);
        }
    }
    match reached.iter().position(|&is_reached| !is_reached) {
        Some(bag) => Err(Violation::UnreachedBag { bag }),
        None => Ok(()),
    }
}

/// Confirms that the bags in `holders` of each node are connected by the tree `edges`:
/// one edge fewer joins two of them than there are of them.
fn check_connected_holders(
    bags: &[Vec<NodeId>],
    edges: &[[usize; 2]],
    holders: &[Vec<usize>],
) -> Result<(), Violation> {
    let mut joining_edges = vec![0; holders.len()];
    for &[first, second] in edges {
        for node in shared(&bags[first], &bags[second]) {
            joining_edges[node.index()] += 1;
        }
    }
    let split = (0..holders.len()).find(|&node| joining_edges[node] + 1 != holders[node].len());
    match split {
        Some(node) => Err(Violation::SplitNode {
            node: NodeId::new(node as u32),
        }),
        None => Ok(()),
    }
}

/// Returns the items in both ascending lists.
fn shared<'a, T: Ord>(first: &'a [T], second: &'a [T]) -> impl Iterator<Item = &'a T> {
    first.iter().filter(|item| second.binary_search(item).is_ok())
}

fn shares_any(first: &[usize], second: &[usize]) -> bool {
    shared(first, second).next().is_some()
}

/// The reason a claimed tree decomposition does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// A bag holds a node the graph does not have.
    UnknownNode { node: NodeId },
    /// This bag holds this node twice.
    RepeatedNode { bag: usize, node: NodeId },
    /// A tree edge names a bag the decomposition does not have.
    UnknownBag { bag: usize },
    /// A tree on this many bags needs one edge fewer, or none if there are no bags.
    EdgeCount { bags: usize, edges: usize },
    /// The tree edges do not reach this bag from the first bag.
    UnreachedBag { bag: usize },
    /// No bag holds this node.
    MissingNode { node: NodeId },
    /// No bag holds both ends of an edge between these nodes.
    UncoveredEdge { first: NodeId, second: NodeId },
    /// The bags that hold this node are not connected in the tree.
    SplitNode { node: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { bag, node } => write!(formatter, "bag {bag} holds node {} twice", node.index()),
            Self::UnknownBag { bag } => write!(formatter, "a tree edge names bag {bag}, which does not exist"),
            Self::EdgeCount { bags, edges } => {
                write!(formatter, "{edges} tree edges cannot join {bags} bags in a tree")
            }
            Self::UnreachedBag { bag } => write!(formatter, "the tree does not reach bag {bag}"),
            Self::MissingNode { node } => write!(formatter, "no bag holds node {}", node.index()),
            Self::UncoveredEdge { first, second } => write!(
                formatter,
                "no bag holds both nodes {} and {} of an edge",
                first.index(),
                second.index()
            ),
            Self::SplitNode { node } => write!(
                formatter,
                "the bags that hold node {} are not connected in the tree",
                node.index()
            ),
        }
    }
}

impl Error for Violation {}
