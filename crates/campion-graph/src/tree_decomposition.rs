//! Tree decompositions from the min-fill and min-degree elimination heuristics and from
//! MCS-M minimal elimination orders, and the minor-min-width lower bound on the treewidth.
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
//! [`mcs_m`] instead gives a minimal elimination order: no fill edge can be left out of
//! its fill graph and keep it chordal, so on a chordal graph it adds no fill.
//!
//! # Neighbours and ties
//!
//! All three see the simple graph underneath, as [`SimpleGraph`] gives it: a self-loop is
//! inert and parallel edges join two nodes once. Of the nodes with the fewest fill edges,
//! or the fewest remaining neighbours, each heuristic eliminates the one with the lowest
//! id, and MCS-M visits next the lowest id of the nodes of highest weight. Every result
//! depends only on which pairs of nodes are joined, so permuting the input edges changes
//! no result.
//!
//! # The algorithm
//!
//! Min-fill and min-degree are the greedy heuristics that Bodlaender and Koster survey. An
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
//! MCS-M, of Berry, Blair, Heggernes and Peyton, numbers the nodes from last to first. It
//! visits next the unvisited node of highest weight, and raises by one the weight of each
//! unvisited node that it reaches along a path whose inner nodes are unvisited and all of
//! lower weight than that node. Those nodes are its later neighbours in a minimal
//! triangulation, and the reverse of the visits is a perfect elimination order of that
//! triangulation, so eliminating in it on an [`EliminationGraph`] adds exactly its fill
//! edges and the bags follow as above. Each visit searches the unvisited nodes in buckets
//! by the highest weight on the path that reached them, so MCS-M takes O(n (n + m)) time
//! for n nodes and m edges, besides the elimination.
//!
//! - H. L. Bodlaender and A. M. C. A. Koster, Treewidth computations I. Upper bounds,
//!   Information and Computation 208(3), 2010.
//! - A. Berry, J. R. S. Blair, P. Heggernes and B. W. Peyton, Maximum cardinality search
//!   for computing minimal triangulations of graphs, Algorithmica 39(4), 2004.
//!
//! # The lower bound
//!
//! The treewidth of a graph is at least its minimum degree, and at least that of each of
//! its minors. [`minor_min_width`], the heuristic MMD+ with the least-degree neighbour
//! that Gogate and Dechter and Bodlaender, Koster and Wolle describe, repeatedly
//! contracts a node of least degree into its neighbour of least degree, each the lowest id
//! of those, and keeps the largest least degree it sees. A node with no neighbours is
//! deleted instead. The contractions are the certificate:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::tree_decomposition::{Instance, minor_min_width};
//!
//! // A four-cycle has treewidth 2, and so least degree 2 to start with.
//! let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
//!
//! let bound = minor_min_width(&square);
//! assert_eq!(bound.bound, 2);
//! assert_eq!(bound.step, 0);
//! assert_eq!(Instance::new(&square).check_minor_min_width(&bound), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! Each contraction takes time in proportion to the contracted node's degree, besides the
//! ordered set of the nodes by degree.
//!
//! - V. Gogate and R. Dechter, A complete anytime algorithm for treewidth, UAI 2004.
//! - H. L. Bodlaender, A. M. C. A. Koster and T. Wolle, Contraction and treewidth lower
//!   bounds, Journal of Graph Algorithms and Applications 10(1), 2006.
//!
//! # Checking
//!
//! [`Instance::check_tree_decomposition`] confirms that a decomposition is a tree
//! decomposition of the graph. It reads the graph and the decomposition alone and shares
//! nothing with the orders. [`Instance::check_minor_min_width`] replays a bound's
//! contractions on the graph's edges and confirms the minimum degree of the minor they
//! lead to, sharing nothing with the bound's search.

use std::cmp::Reverse;
use std::collections::BTreeSet;

use crate::{EliminationGraph, EliminationStep, Graph, NodeId, SimpleGraph};

mod check;
mod minor_min_width;

pub use check::{Instance, MinorViolation, Violation};
pub use minor_min_width::{Contraction, MinorMinWidth, minor_min_width};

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

/// An elimination order from [`min_fill`], [`min_degree`] or [`mcs_m`], with its fill edges and tree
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
    min_fill_until(graph, || false).expect("an elimination that never stops reaches its end")
}

/// [`min_fill`] that calls `should_stop` before it scores the nodes and before each
/// elimination, and returns `None` as soon as that returns `true`. Between two calls it
/// eliminates one node and rescores the nodes whose fill count that elimination changed. When
/// `should_stop` never returns `true`, the result is [`min_fill`]'s.
pub fn min_fill_until(graph: &Graph, should_stop: impl FnMut() -> bool) -> Option<Elimination> {
    eliminate_greedily(graph, EliminationGraph::fill_count, should_stop)
}

/// Eliminates next the node with the fewest remaining neighbours, the one with the lowest
/// id of those, and returns the order and its tree decomposition.
pub fn min_degree(graph: &Graph) -> Elimination {
    eliminate_greedily(graph, |remaining, node| u64::from(remaining.degree(node)), || false)
        .expect("an elimination that never stops reaches its end")
}

/// Eliminates the nodes in the order that maximum cardinality search with minimal fill
/// (MCS-M) gives, whose fill graph is a minimal triangulation, and returns the order and
/// its tree decomposition.
pub fn mcs_m(graph: &Graph) -> Elimination {
    let order = minimal_elimination_order(&SimpleGraph::new(graph));
    let mut remaining = EliminationGraph::new(graph);
    let mut record = EliminationRecord::with_capacity(order.len());
    for node in order {
        let step = remaining.eliminate(node);
        record.push(node, step);
    }
    record.finish()
}

/// Eliminates every node, each time the remaining node with the lowest `score`, ties
/// going to the lowest id. Calls `should_stop` before scoring and before each
/// elimination, and returns `None` once it returns `true`.
fn eliminate_greedily(
    graph: &Graph,
    score: impl Fn(&EliminationGraph, NodeId) -> u64,
    mut should_stop: impl FnMut() -> bool,
) -> Option<Elimination> {
    if should_stop() {
        return None;
    }
    let mut remaining = EliminationGraph::new(graph);
    let nodes = (0..graph.node_count()).map(NodeId::new);
    let mut scores: Vec<u64> = nodes.clone().map(|node| score(&remaining, node)).collect();
    let mut queue: BTreeSet<(u64, NodeId)> = nodes.map(|node| (scores[node.index()], node)).collect();
    let mut record = EliminationRecord::with_capacity(scores.len());
    while let Some((_, node)) = queue.pop_first() {
        if should_stop() {
            return None;
        }
        let step = remaining.eliminate(node);
        for &updated in &step.updated {
            let entry = &mut scores[updated.index()];
            queue.remove(&(*entry, updated));
            *entry = score(&remaining, updated);
            queue.insert((*entry, updated));
        }
        record.push(node, step);
    }
    Some(record.finish())
}

/// The order, fill edges and bags of the nodes eliminated so far.
struct EliminationRecord {
    order: Vec<NodeId>,
    fill_edges: Vec<[NodeId; 2]>,
    bags: Vec<Vec<NodeId>>,
}

impl EliminationRecord {
    fn with_capacity(node_count: usize) -> Self {
        Self {
            order: Vec::with_capacity(node_count),
            fill_edges: Vec::new(),
            bags: Vec::with_capacity(node_count),
        }
    }

    /// Records that `node` was eliminated next, as `step` reports.
    fn push(&mut self, node: NodeId, step: EliminationStep) {
        self.order.push(node);
        self.fill_edges.extend(step.fill_edges);
        let mut bag = step.neighbours;
        bag.push(node);
        bag.sort_unstable();
        self.bags.push(bag);
    }

    /// Joins the bags into a tree and returns the elimination.
    fn finish(self) -> Elimination {
        let edges = join_bags(&self.order, &self.bags);
        Elimination {
            order: self.order,
            fill_edges: self.fill_edges,
            decomposition: TreeDecomposition { bags: self.bags, edges },
        }
    }
}

/// Numbers the nodes from last to first by MCS-M and returns them in elimination order,
/// the reverse of the visits.
///
/// Each step visits the unvisited node of highest weight, the lowest id of those, and
/// raises the weight of every unvisited node it reaches through unvisited nodes all of
/// lower weight than that node.
fn minimal_elimination_order(graph: &SimpleGraph) -> Vec<NodeId> {
    let node_count = graph.node_count() as usize;
    let mut weights = vec![0_usize; node_count];
    let mut visited = vec![false; node_count];
    let mut visits = Vec::with_capacity(node_count);
    for _ in 0..node_count {
        let next = (0..node_count)
            .filter(|&node| !visited[node])
            .max_by_key(|&node| (weights[node], Reverse(node)))
            .map(|node| NodeId::new(node as u32))
            .expect("an unvisited node remains");
        visited[next.index()] = true;
        for raised in nodes_to_raise(graph, &weights, &visited, next) {
            weights[raised.index()] += 1;
        }
        visits.push(next);
    }
    visits.reverse();
    visits
}

/// Returns the unvisited nodes that `start` reaches through unvisited nodes whose weights
/// are all lower than the reached node's own.
///
/// The search is a bottleneck search: it explores the unvisited nodes in buckets by the
/// highest weight on the path that reached them, counting the node itself, so each node is
/// first reached along a path whose highest inner weight is least. It takes O(n + m) time.
fn nodes_to_raise(graph: &SimpleGraph, weights: &[usize], visited: &[bool], start: NodeId) -> Vec<NodeId> {
    let mut reached = visited.to_vec();
    let mut buckets: Vec<Vec<NodeId>> = vec![Vec::new(); weights.len()];
    let mut raised = Vec::new();
    for &neighbour in graph.neighbours(start) {
        if !reached[neighbour.index()] {
            reached[neighbour.index()] = true;
            raised.push(neighbour);
            buckets[weights[neighbour.index()]].push(neighbour);
        }
    }
    for level in 0..buckets.len() {
        while let Some(node) = buckets[level].pop() {
            for &neighbour in graph.neighbours(node) {
                if reached[neighbour.index()] {
                    continue;
                }
                reached[neighbour.index()] = true;
                let weight = weights[neighbour.index()];
                if weight > level {
                    raised.push(neighbour);
                    buckets[weight].push(neighbour);
                } else {
                    buckets[level].push(neighbour);
                }
            }
        }
    }
    raised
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
