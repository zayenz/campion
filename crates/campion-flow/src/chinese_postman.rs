//! The Chinese postman problem: a shortest closed walk that traverses every edge of a
//! graph or digraph at least once.
//!
//! An [`Instance`] holds a [`Digraph`] or a [`Graph`] with a weight per edge, and
//! [`solve`] returns its [`PostmanOutcome`]: an optimal [`Tour`], or a [`ClosedSet`] that
//! proves no closed walk covers every edge. Each carries what a check of [`Instance`]
//! confirms without trusting the solve:
//!
//! ```
//! use campion_flow::chinese_postman::{Instance, PostmanOutcome, solve};
//! use campion_graph::Graph;
//!
//! // A path of two edges is walked there and back.
//! let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let instance = Instance::undirected(path, vec![2, 3])?;
//!
//! let PostmanOutcome::Optimal(tour) = solve(&instance)? else { panic!("the path is connected") };
//! assert_eq!(tour.weight, 10);
//! assert_eq!(tour.walk.len(), 4);
//! assert_eq!(instance.check_tour(&tour), Ok(10));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - Weights are `i64` and at least zero. A negative weight is an
//!   [`InstanceError::NegativeWeight`].
//! - A walk is a sequence of [`ArcId`]s: arc `2e` traverses edge `e` from its first end to
//!   its second, and arc `2e + 1` back. On a digraph every arc is forward.
//! - Parallel edges and self-loops are kept, and each must be traversed. Nodes without
//!   edges play no part, and a graph without edges has the empty walk, of weight zero.
//!
//! # The algorithm
//!
//! A closed walk traverses each edge a whole number of times, at least once. Those counts
//! form a closed walk exactly when the edges are connected and every node is balanced, and
//! an Euler circuit of the edges taken that many times, found by Hierholzer's algorithm,
//! is then the walk. So the walk adds to the edges, once each, the cheapest extra
//! traversals that balance every node.
//!
//! - **Digraph.** A node with more edges in than out must leave by extra traversals, and
//!   one with more out than in must be entered. The extra traversals are a minimum-cost
//!   flow from the first to the second, on edges of infinite capacity with their weights
//!   as costs, which [`ssp`] solves.
//! - **Graph.** Every node needs even degree. Shortest paths from each node of odd degree,
//!   by Dijkstra's algorithm from `campion-path-search`, give the cost of pairing up two
//!   of them, and a [minimum weight perfect
//!   matching](campion_graph::matching::minimum_weight_perfect_matching) on the odd nodes
//!   chooses the pairs. Each edge of a pair's path is traversed once more.
//!
//! First of all, the edges must be connected: on a graph all in one component, and on a
//! digraph all in one strongly connected component. Otherwise the outcome is
//! [`PostmanOutcome::Infeasible`]. The flow on a strongly connected digraph is then always
//! feasible, and with no negative cost it is bounded.
//!
//! For n nodes, m edges and t nodes of odd degree, a digraph takes the time of
//! [`ssp`], and a graph O(t m log m) for the searches and the time of the
//! matching on t nodes and t(t − 1)/2 edges. The Euler circuit takes O(n + m) time plus
//! the length of the walk.
//!
//! - M.-K. Kwan, Graphic programming using odd or even points, Chinese Mathematics 1, 1962.
//! - J. Edmonds and E. L. Johnson, Matching, Euler tours and the Chinese postman,
//!   Mathematical Programming 5, 1973.
//! - C. Hierholzer, Über die Möglichkeit, einen Linienzug ohne Wiederholung und ohne
//!   Unterbrechung zu umfahren, Mathematische Annalen 6, 1873.
//!
//! # Certificates
//!
//! A [`Tour`] carries the certificate of its extra traversals, and
//! [`Instance::check_tour`] confirms the tour from it:
//!
//! - The walk is closed, follows the graph, takes every edge at least once and goes along
//!   arcs only forward on a digraph. Its weight is the tour's.
//! - On a digraph, [`Certificate::Directed`] holds the flow of extra traversals with its
//!   potentials, and [`Network::check_optimal`] proves it a minimum-cost flow.
//! - On a graph, [`Certificate::Undirected`] holds a [`Pairing`]: the shortest paths from
//!   each odd node, which the path check of `campion-path-search` proves, and a matching
//!   of the odd nodes, which [`WeightedInstance::check_minimum_perfect`] proves a lightest
//!   perfect matching under the distances of those paths.
//! - The walk weighs the edges' total plus that optimum, which every closed walk over the
//!   edges must pay at least.
//!
//! [`Instance::check_infeasible`] confirms a [`ClosedSet`]: no edge leaves the set, and
//! there are edges both at the set and away from it. A closed walk over every edge would
//! visit both sides and so would have to leave the set.
//!
//! # Range
//!
//! [`solve`] refuses weights that could overflow its arithmetic as [`Overflow`]: those
//! outside the range of [`Network`], of the path search or of the matching, which is
//! applied to the distances between odd nodes, and a walk whose weight is not a finite
//! `i64`. A weight of `i64::MAX`, the infinity of [`Cost`], is always
//! refused.
//!
//! [`WeightedInstance::check_minimum_perfect`]: campion_graph::matching::WeightedInstance::check_minimum_perfect

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::matching::{PerfectMatchingOutcome, WeightedMatching, minimum_weight_perfect_matching};
use campion_graph::{ArcId, Digraph, EdgeId, Graph, NodeId};
use campion_path_search::dijkstra;
use campion_path_search::single_source::{self, ShortestPaths};

use crate::network::{Arc, FlowOutcome, INFINITE_CAPACITY, Network, NetworkError, OptimalFlow};
use crate::{FlowCost, ssp};

mod check;

pub use check::Violation;

/// A graph or digraph whose every edge must be traversed, with a weight per edge at least
/// zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    graph: AnyGraph,
    weights: Vec<i64>,
}

/// The graph of an [`Instance`], of either kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnyGraph {
    /// Each edge is traversed from its first end to its second only.
    Directed(Digraph),
    /// Each edge may be traversed either way.
    Undirected(Graph),
}

impl Instance {
    /// Builds an instance on `graph`, with a weight per edge, indexed by [`EdgeId`]. It
    /// checks that there is a weight per edge and that none is negative.
    pub fn directed(graph: Digraph, weights: Vec<i64>) -> Result<Self, InstanceError> {
        Self::new(AnyGraph::Directed(graph), weights)
    }

    /// Builds an instance on `graph`, with the checks of [`directed`](Self::directed).
    pub fn undirected(graph: Graph, weights: Vec<i64>) -> Result<Self, InstanceError> {
        Self::new(AnyGraph::Undirected(graph), weights)
    }

    fn new(graph: AnyGraph, weights: Vec<i64>) -> Result<Self, InstanceError> {
        let edges = graph.edges().len();
        if weights.len() != edges {
            return Err(InstanceError::WeightCount {
                edges,
                weights: weights.len(),
            });
        }
        if let Some(position) = weights.iter().position(|&weight| weight < 0) {
            return Err(InstanceError::NegativeWeight {
                edge: EdgeId::new(position as u32),
            });
        }
        Ok(Self { graph, weights })
    }

    pub fn graph(&self) -> &AnyGraph {
        &self.graph
    }

    /// Returns each edge's weight, indexed by [`EdgeId`].
    pub fn weights(&self) -> &[i64] {
        &self.weights
    }
}

impl AnyGraph {
    pub fn node_count(&self) -> u32 {
        match self {
            Self::Directed(graph) => graph.node_count(),
            Self::Undirected(graph) => graph.node_count(),
        }
    }

    /// Returns the ends of every edge, indexed by [`EdgeId`].
    pub fn edges(&self) -> &[[NodeId; 2]] {
        match self {
            Self::Directed(graph) => graph.edges(),
            Self::Undirected(graph) => graph.edges(),
        }
    }

    pub fn is_directed(&self) -> bool {
        matches!(self, Self::Directed(_))
    }

    /// Returns the arcs that a walk can take from `node`.
    fn arcs_leaving(&self, node: NodeId) -> &[ArcId] {
        match self {
            Self::Directed(graph) => graph.out_arcs(node),
            Self::Undirected(graph) => graph.arcs(node),
        }
    }

    fn head(&self, arc: ArcId) -> NodeId {
        match self {
            Self::Directed(graph) => graph.head(arc),
            Self::Undirected(graph) => graph.head(arc),
        }
    }
}

/// The outcome of [`solve`], with the certificate that a check of [`Instance`] confirms:
/// [`check_tour`](Instance::check_tour) or [`check_infeasible`](Instance::check_infeasible).
#[derive(Debug, Clone, PartialEq)]
pub enum PostmanOutcome {
    Optimal(Tour),
    Infeasible(ClosedSet),
}

/// A shortest closed walk over every edge, with the certificate that proves it shortest.
#[derive(Debug, Clone, PartialEq)]
pub struct Tour {
    /// The arcs of the walk in order. Each starts where the one before it ends, and the
    /// last ends where the first starts.
    pub walk: Vec<ArcId>,
    /// The total weight of the walk's arcs.
    pub weight: i64,
    pub certificate: Certificate,
}

/// What proves the extra traversals of a [`Tour`] the cheapest, as
/// [the module documentation](self#certificates) describes.
#[derive(Debug, Clone, PartialEq)]
pub enum Certificate {
    /// The extra traversals of a digraph, as an optimal flow of the network with the
    /// digraph's edges, each of infinite capacity and costing its weight, in which a node
    /// supplies its edges in minus its edges out.
    Directed(OptimalFlow<i64>),
    /// The extra traversals of a graph.
    Undirected(Pairing),
}

/// The pairs of odd nodes of a graph that extra traversals join, and the paths between
/// them.
#[derive(Debug, Clone, PartialEq)]
pub struct Pairing {
    /// The nodes of odd degree, in ascending order. A self-loop adds two to a degree.
    pub odd_nodes: Vec<NodeId>,
    /// The shortest paths from each odd node, in the order of `odd_nodes`.
    pub paths: Vec<ShortestPaths<i64>>,
    /// A lightest perfect matching of the complete graph on the odd nodes, whose node `i`
    /// is `odd_nodes[i]`, and whose edges join each pair `i < j`, in ascending order of
    /// `i`, then `j`, weighing the distance from the first to the second.
    pub matching: WeightedMatching<i64>,
}

/// A set of nodes that no edge leaves, with edges at it and away from it, which proves
/// that no closed walk traverses every edge. On a graph an edge leaves the set when one
/// end is inside and the other outside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedSet {
    /// Whether each node is in the set, indexed by [`NodeId`].
    pub inside: Vec<bool>,
}

/// Finds a shortest closed walk over every edge of `instance`, or the set that proves
/// there is none, as [the module](self) describes. It returns [`Overflow`] for weights out
/// of [range](self#range).
pub fn solve(instance: &Instance) -> Result<PostmanOutcome, Overflow> {
    let weights = &instance.weights;
    if weights.iter().any(|weight| weight.is_infinite()) {
        return Err(Overflow);
    }
    if let Some(set) = closed_set(&instance.graph) {
        return Ok(PostmanOutcome::Infeasible(set));
    }
    let (extras, certificate) = match &instance.graph {
        AnyGraph::Directed(graph) => balance_by_flow(graph, weights)?,
        AnyGraph::Undirected(graph) => pair_odd_nodes(graph, weights)?,
    };
    let traversals: Vec<i64> = extras.iter().map(|&extra| extra + 1).collect();
    let weight = walk_weight(weights, &traversals).ok_or(Overflow)?;
    let walk = euler_circuit(&instance.graph, traversals);
    Ok(PostmanOutcome::Optimal(Tour {
        walk,
        weight,
        certificate,
    }))
}

/// Returns a [`ClosedSet`] if the edges are not all in one component, strongly connected
/// on a digraph. The set holds what the first end of edge 0 reaches if that misses an edge,
/// and on a digraph otherwise what cannot reach that end, if that holds an edge.
fn closed_set(graph: &AnyGraph) -> Option<ClosedSet> {
    let [root, _] = *graph.edges().first()?;
    let has_edge = nodes_with_edges(graph);
    let misses_edge = |reached: &[bool]| {
        has_edge
            .iter()
            .zip(reached)
            .any(|(&has, &is_reached)| has && !is_reached)
    };

    let forward = reached(
        graph.node_count(),
        root,
        |node| graph.arcs_leaving(node),
        |arc| graph.head(arc),
    );
    if misses_edge(&forward) {
        return Some(ClosedSet { inside: forward });
    }
    let AnyGraph::Directed(digraph) = graph else {
        return None;
    };
    let backward = reached(
        digraph.node_count(),
        root,
        |node| digraph.in_arcs(node),
        |arc| digraph.head(arc),
    );
    if misses_edge(&backward) {
        let inside = backward.iter().map(|&is_reached| !is_reached).collect();
        return Some(ClosedSet { inside });
    }
    None
}

/// Returns whether each node is an end of some edge.
fn nodes_with_edges(graph: &AnyGraph) -> Vec<bool> {
    let mut has_edge = vec![false; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        has_edge[first.index()] = true;
        has_edge[second.index()] = true;
    }
    has_edge
}

/// Returns whether a search from `root` along the arcs that `arcs_of` gives reaches each
/// node.
fn reached<'a>(
    nodes: u32,
    root: NodeId,
    arcs_of: impl Fn(NodeId) -> &'a [ArcId],
    head: impl Fn(ArcId) -> NodeId,
) -> Vec<bool> {
    let mut is_reached = vec![false; nodes as usize];
    is_reached[root.index()] = true;
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        for &arc in arcs_of(node) {
            let next = head(arc);
            if !is_reached[next.index()] {
                is_reached[next.index()] = true;
                pending.push(next);
            }
        }
    }
    is_reached
}

/// Returns the extra traversals of each edge of a strongly connected `graph`, as the
/// optimal flow of [`extra_traversal_network`], and that flow as their certificate.
fn balance_by_flow(graph: &Digraph, weights: &[i64]) -> Result<(Vec<i64>, Certificate), Overflow> {
    let network = extra_traversal_network(graph, weights).map_err(|_| Overflow)?;
    match ssp::solve(&network).expect("a solve on i64 never rounds") {
        FlowOutcome::Optimal(optimal) => Ok((optimal.flows.clone(), Certificate::Directed(optimal))),
        FlowOutcome::Infeasible(_) | FlowOutcome::Unbounded(_) => {
            unreachable!("infinite edges on strongly connected nodes carry any supplies, and no cost is negative")
        }
    }
}

/// Builds the network of [`Certificate::Directed`].
fn extra_traversal_network(graph: &Digraph, weights: &[i64]) -> Result<Network<i64>, NetworkError> {
    let mut supplies = vec![0; graph.node_count() as usize];
    for &[tail, head] in graph.edges() {
        supplies[tail.index()] -= 1;
        supplies[head.index()] += 1;
    }
    let arcs = weights
        .iter()
        .map(|&cost| Arc {
            lower: 0,
            capacity: INFINITE_CAPACITY,
            cost,
        })
        .collect();
    Network::new(graph.clone(), supplies, arcs)
}

/// Returns the extra traversals of each edge of a connected `graph`: once along the path
/// of each pair that a lightest perfect matching of its odd nodes chooses, with the
/// [`Pairing`] that certifies them.
fn pair_odd_nodes(graph: &Graph, weights: &[i64]) -> Result<(Vec<i64>, Certificate), Overflow> {
    let odd_nodes = odd_nodes(graph);
    let paths = odd_nodes
        .iter()
        .map(|&source| {
            // The weights have passed every other check of the instance.
            let instance = single_source::Instance::undirected(graph, weights, source).map_err(|_| Overflow)?;
            Ok(dijkstra::shortest_paths(&instance).expect("no weight is negative"))
        })
        .collect::<Result<Vec<_>, Overflow>>()?;
    let (pairs, distances) = odd_pairs(&odd_nodes, &paths);
    let matching = match minimum_weight_perfect_matching(&pairs, &distances).map_err(|_| Overflow)? {
        PerfectMatchingOutcome::Optimal(matching) => matching,
        PerfectMatchingOutcome::Infeasible { .. } => {
            unreachable!("a complete graph on an even number of nodes has a perfect matching")
        }
    };

    let mut extras = vec![0; weights.len()];
    for &pair in &matching.edges {
        let [first, second] = pairs.ends(pair);
        let parents = &paths[first.index()].parents;
        let mut node = odd_nodes[second.index()];
        while let Some(edge) = parents[node.index()] {
            extras[edge.index()] += 1;
            let [one, other] = graph.ends(edge);
            node = if one == node { other } else { one };
        }
    }
    let pairing = Pairing {
        odd_nodes,
        paths,
        matching,
    };
    Ok((extras, Certificate::Undirected(pairing)))
}

/// Returns the nodes of odd degree of `graph`, in ascending order.
fn odd_nodes(graph: &Graph) -> Vec<NodeId> {
    let mut is_odd = vec![false; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        is_odd[first.index()] ^= true;
        is_odd[second.index()] ^= true;
    }
    let odd = is_odd.iter().enumerate().filter(|&(_, &is_odd)| is_odd);
    odd.map(|(index, _)| NodeId::new(index as u32)).collect()
}

/// Returns the complete graph on the odd nodes and the distance of each of its edges, as
/// [`Pairing::matching`] describes them.
fn odd_pairs(odd_nodes: &[NodeId], paths: &[ShortestPaths<i64>]) -> (Graph, Vec<i64>) {
    let count = odd_nodes.len() as u32;
    let pairs = (0..count).flat_map(|first| (first + 1..count).map(move |second| (first, second)));
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = pairs.unzip();
    let distances = firsts
        .iter()
        .zip(&seconds)
        .map(|(&first, &second)| paths[first as usize].distances[odd_nodes[second as usize].index()])
        .collect();
    let graph = Graph::from_edges(count, &firsts, &seconds).expect("each pair joins two odd nodes");
    (graph, distances)
}

/// Returns the total weight of traversing each edge `traversals` times, or `None` if it is
/// not a finite `i64`.
fn walk_weight(weights: &[i64], traversals: &[i64]) -> Option<i64> {
    weights
        .iter()
        .zip(traversals)
        .try_fold(0_i64, |total, (&weight, &count)| {
            total.checked_plus(weight.times(count)?)
        })
}

/// Returns an Euler circuit of the edges of `graph`, each taken `traversals` times, which
/// must be connected and balanced. It starts at the first end of edge 0.
fn euler_circuit(graph: &AnyGraph, mut traversals: Vec<i64>) -> Vec<ArcId> {
    let Some(&[start, _]) = graph.edges().first() else {
        return Vec::new();
    };
    // Each node's next arc to try, which only moves past arcs whose edge is used up.
    let mut next_arc = vec![0; graph.node_count() as usize];
    let mut circuit = Vec::new();
    let mut stack: Vec<(NodeId, Option<ArcId>)> = vec![(start, None)];
    while let Some(&(node, entry)) = stack.last() {
        let arcs = graph.arcs_leaving(node);
        let cursor = &mut next_arc[node.index()];
        while *cursor < arcs.len() && traversals[arcs[*cursor].edge().index()] == 0 {
            *cursor += 1;
        }
        if let Some(&arc) = arcs.get(*cursor) {
            traversals[arc.edge().index()] -= 1;
            stack.push((graph.head(arc), Some(arc)));
        } else {
            stack.pop();
            circuit.extend(entry);
        }
    }
    circuit.reverse();
    circuit
}

/// The reason an [`Instance`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// There is not one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of `edge` is below zero.
    NegativeWeight { edge: EdgeId },
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::NegativeWeight { edge } => write!(formatter, "edge {} has a negative weight", edge.index()),
        }
    }
}

impl Error for InstanceError {}

/// The error of a [`solve`] whose weights are out of [range](self#range).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow;

impl Display for Overflow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the weights could overflow the walk's arithmetic")
    }
}

impl Error for Overflow {}
