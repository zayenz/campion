//! Tree decompositions from the min-fill and min-degree elimination heuristics.
//!
//! A tree decomposition of a graph is a tree whose nodes are bags of graph nodes, such
//! that every graph node is in some bag, both ends of every edge are together in some
//! bag, and the bags that hold any one graph node form a connected subtree. Its width is
//! the size of its largest bag minus one, and the treewidth of a graph is the least width
//! of its tree decompositions. Finding the treewidth is NP-hard, so these heuristics give
//! an upper bound.
//!
//! Eliminating the nodes in some order, each time joining the remaining neighbours of a
//! node to each other with fill edges, gives a chordal fill graph and a decomposition.
//! [`min_fill`] eliminates next the node that adds the fewest fill edges, and
//! [`min_degree`] the node with the fewest remaining neighbours:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::tree_decomposition::{Instance, min_degree, min_fill};
//!
//! // A four-cycle needs one fill edge, which gives width 2.
//! let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
//!
//! let elimination = min_fill(&square);
//! assert_eq!(elimination.fill_edges.len(), 1);
//! assert_eq!(elimination.decomposition.width(), 2);
//! assert_eq!(Instance::new(&square).check_tree_decomposition(&elimination.decomposition), Ok(()));
//! assert_eq!(min_degree(&square).decomposition.width(), 2);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Neighbours and ties
//!
//! Both heuristics see the simple graph underneath, as [`SimpleGraph`](crate::SimpleGraph)
//! gives it: a self-loop is inert and parallel edges join two nodes once. Of the nodes with
//! the fewest fill edges, or the fewest remaining neighbours, each eliminates the one with
//! the lowest id. Every result depends only on which pairs of nodes are joined, so
//! permuting the input edges changes no result.
//!
//! # The algorithm
//!
//! Both are the greedy heuristics that Bodlaender and Koster survey. An
//! [`EliminationGraph`] keeps every remaining node's degree and fill count current, and an
//! ordered set holds the remaining nodes by (count, id). After each elimination only the
//! nodes it reports updated move in the set. Eliminating a node of `d` remaining neighbours
//! takes O(d² Δ) time for the largest degree Δ in the fill graph.
//!
//! The bag of a node is the node with its neighbours when it is eliminated, which are its
//! later neighbours in the fill graph, so the decomposition has one bag per node, in the
//! order of elimination. Each bag joins the bag of its earliest-eliminated other member, and
//! a bag with no other member, the last of its connected component, joins the last bag.
//! On a chordal graph min-fill eliminates only nodes whose neighbours are already joined,
//! so it adds no fill and its width is the treewidth: the size of the largest clique minus
//! one. Min-degree can add fill on a chordal graph, as on two four-node cliques joined
//! through a node of degree two, and then its width is only an upper bound.
//!
//! - H. L. Bodlaender and A. M. C. A. Koster, Treewidth computations I. Upper bounds,
//!   Information and Computation 208(3), 2010.
//!
//! # Checking
//!
//! [`Instance::check_tree_decomposition`] confirms that a decomposition is a tree
//! decomposition of the graph. It reads the graph and the decomposition alone and shares
//! nothing with the heuristics.

use std::collections::BTreeSet;

use crate::{EliminationGraph, Graph, NodeId};

mod check;

pub use check::{Instance, Violation};

/// A tree of bags of graph nodes, which [`Instance::check_tree_decomposition`] checks
/// against a graph.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeDecomposition {
    /// The graph nodes of each bag.
    pub bags: Vec<Vec<NodeId>>,
    /// The tree's edges, each joining two bags by their index in `bags`.
    pub edges: Vec<[usize; 2]>,
}

impl TreeDecomposition {
    /// Returns the size of the largest bag minus one, or zero if there are no bags.
    pub fn width(&self) -> u32 {
        let largest = self.bags.iter().map(Vec::len).max().unwrap_or(0);
        largest.saturating_sub(1) as u32
    }
}

/// An elimination order from [`min_fill`] or [`min_degree`], with its fill edges and tree
/// decomposition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elimination {
    /// Every node once, in the order of elimination.
    pub order: Vec<NodeId>,
    /// The fill edges, each with its lower node first, in the order they were added.
    /// With the graph's edges they form a chordal graph, of which `order` is a perfect
    /// elimination order.
    pub fill_edges: Vec<[NodeId; 2]>,
    /// The decomposition, in which bag `i` holds `order[i]` and its later neighbours in
    /// the fill graph, in ascending order.
    pub decomposition: TreeDecomposition,
}

/// Eliminates next the node that adds the fewest fill edges, the one with the lowest id
/// of those, and returns the order and its tree decomposition.
pub fn min_fill(graph: &Graph) -> Elimination {
    eliminate_greedily(graph, EliminationGraph::fill_count)
}

/// Eliminates next the node with the fewest remaining neighbours, the one with the lowest
/// id of those, and returns the order and its tree decomposition.
pub fn min_degree(graph: &Graph) -> Elimination {
    eliminate_greedily(graph, |remaining, node| u64::from(remaining.degree(node)))
}

/// Eliminates every node, each time the remaining node with the lowest `score`, ties
/// going to the lowest id.
fn eliminate_greedily(graph: &Graph, score: impl Fn(&EliminationGraph, NodeId) -> u64) -> Elimination {
    let mut remaining = EliminationGraph::new(graph);
    let nodes = (0..graph.node_count()).map(NodeId::new);
    let mut scores: Vec<u64> = nodes.clone().map(|node| score(&remaining, node)).collect();
    let mut queue: BTreeSet<(u64, NodeId)> = nodes.map(|node| (scores[node.index()], node)).collect();
    let mut order = Vec::with_capacity(scores.len());
    let mut fill_edges = Vec::new();
    let mut bags = Vec::with_capacity(scores.len());
    while let Some((_, node)) = queue.pop_first() {
        let step = remaining.eliminate(node);
        for &updated in &step.updated {
            let entry = &mut scores[updated.index()];
            queue.remove(&(*entry, updated));
            *entry = score(&remaining, updated);
            queue.insert((*entry, updated));
        }
        order.push(node);
        fill_edges.extend(step.fill_edges);
        let mut bag = step.neighbours;
        bag.push(node);
        bag.sort_unstable();
        bags.push(bag);
    }
    let edges = join_bags(&order, &bags);
    Elimination {
        order,
        fill_edges,
        decomposition: TreeDecomposition { bags, edges },
    }
}

/// Joins each bag, of `order[i]` and its later neighbours, to the bag of its
/// earliest-eliminated other member, or to the last bag if it has none. Every edge leads
/// to a later bag, so the bags form a tree.
fn join_bags(order: &[NodeId], bags: &[Vec<NodeId>]) -> Vec<[usize; 2]> {
    let mut positions = vec![0; order.len()];
    for (position, node) in order.iter().enumerate() {
        positions[node.index()] = position;
    }
    let last = bags.len().saturating_sub(1);
    (0..last)
        .map(|bag| {
            let later = bags[bag]
                .iter()
                .map(|node| positions[node.index()])
                .filter(|&other| other != bag);
            [bag, later.min().unwrap_or(last)]
        })
        .collect()
}
