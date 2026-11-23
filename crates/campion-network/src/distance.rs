//! The input of the distance measures: a [`Graph`] or a [`Digraph`], unweighted or with
//! a weight per edge, and the rules that make its distances well defined.
//!
//! ```
//! use campion_graph::{EdgeId, Graph};
//! use campion_network::distance::{Instance, WeightError};
//!
//! let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let unweighted = Instance::undirected(&graph);
//! let weighted = Instance::weighted_undirected(&graph, &[2, 5])?;
//! assert_eq!(unweighted.node_count(), weighted.node_count());
//!
//! let error = Instance::weighted_undirected(&graph, &[2, 0]).unwrap_err();
//! assert_eq!(error, WeightError::NonPositive { edge: EdgeId::new(1) });
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Multigraphs
//!
//! Every graph is accepted, with self-loops and parallel edges, and the distances are
//! those of the simple graph underneath it, as in NetworkX:
//!
//! - a self-loop never shortens a path, so it is ignored;
//! - parallel edges count once without weights, and the lightest serves with weights.
//!
//! An edge of a [`Graph`] runs both ways, and an edge of a [`Digraph`] from its source
//! to its target only, so the distance from one node to another in a digraph can differ
//! from the distance back.
//!
//! # Weights
//!
//! Without weights a distance is the number of edges on a shortest path, which a
//! breadth-first search over [`SimpleGraph`] or [`SimpleDigraph`] finds. With weights it
//! is the least sum of weights along a path, which [`DijkstraWorkspace`] from
//! `campion-path-search` finds. Weights are `i64` and must be strictly positive and
//! finite, so a [`WeightError`] refuses:
//!
//! - a slice without one weight per edge;
//! - a weight of zero or below, which would put two different nodes zero apart;
//! - `i64::MAX`, which is infinity for [`Cost`](campion_core::Cost) and would make its
//!   edge absent;
//! - weights so large that a sum could saturate, by the
//!   [range rule](campion_path_search::single_source#range) of `campion-path-search`.
//!   With weights of at most W on n nodes, kW must stay below `i64::MAX`, where k is 4n
//!   rounded up to a power of two. Every distance is then below kW / 2.
//!
//! A self-loop is never part of a path, but its weight is checked like any other.

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, EdgeId, Graph, NodeId, SimpleDigraph, SimpleGraph};
use campion_path_search::dijkstra::DijkstraWorkspace;
use campion_path_search::single_source::{self, PathError};

/// A graph or digraph, with or without weights, whose distances the measures take.
///
/// It borrows the graph and the weights, and builds the simple graph underneath on
/// construction, in time and space linear in the graph's size, so that no measure
/// builds it again.
#[derive(Debug, Clone)]
pub struct Instance<'a> {
    topology: Topology<'a>,
    weights: Option<&'a [i64]>,
}

/// The graph of an [`Instance`] and the simple graph underneath it.
#[derive(Debug, Clone)]
pub(crate) enum Topology<'a> {
    Undirected { graph: &'a Graph, simple: SimpleGraph },
    Directed { graph: &'a Digraph, simple: SimpleDigraph },
}

impl<'a> Instance<'a> {
    /// Takes the distances of `graph` without weights, each edge running both ways.
    pub fn undirected(graph: &'a Graph) -> Self {
        Self {
            topology: Topology::undirected(graph),
            weights: None,
        }
    }

    /// Takes the distances of `graph` without weights, each edge running from its source
    /// to its target.
    pub fn directed(graph: &'a Digraph) -> Self {
        Self {
            topology: Topology::directed(graph),
            weights: None,
        }
    }

    /// Takes the distances of `graph` with a weight per edge, indexed by [`EdgeId`], each
    /// edge running both ways. It checks the weights as [the module](self#weights)
    /// describes.
    pub fn weighted_undirected(graph: &'a Graph, weights: &'a [i64]) -> Result<Self, WeightError> {
        confirm_weights(graph.edge_count(), weights)?;
        if graph.node_count() > 0 {
            single_source::Instance::undirected(graph, weights, NodeId::new(0)).map_err(overflow_only)?;
        }
        Ok(Self {
            topology: Topology::undirected(graph),
            weights: Some(weights),
        })
    }

    /// Takes the distances of `graph` with a weight per edge, indexed by [`EdgeId`], each
    /// edge running from its source to its target. It checks the weights as
    /// [the module](self#weights) describes.
    pub fn weighted_directed(graph: &'a Digraph, weights: &'a [i64]) -> Result<Self, WeightError> {
        confirm_weights(graph.edge_count(), weights)?;
        if graph.node_count() > 0 {
            single_source::Instance::directed(graph, weights, NodeId::new(0)).map_err(overflow_only)?;
        }
        Ok(Self {
            topology: Topology::directed(graph),
            weights: Some(weights),
        })
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> u32 {
        match &self.topology {
            Topology::Undirected { graph, .. } => graph.node_count(),
            Topology::Directed { graph, .. } => graph.node_count(),
        }
    }

    /// Returns whether each edge runs from its source to its target only.
    pub fn is_directed(&self) -> bool {
        matches!(self.topology, Topology::Directed { .. })
    }

    /// Returns the number of edges, self-loops and parallel edges included.
    pub(crate) fn edge_count(&self) -> u32 {
        self.edges().len() as u32
    }

    pub(crate) fn topology(&self) -> &Topology<'a> {
        &self.topology
    }

    /// Returns the length of `edge`: its weight, or 1 without weights.
    pub(crate) fn edge_length(&self, edge: EdgeId) -> u64 {
        // A confirmed weight is positive, so it converts exactly.
        self.weights.map_or(1, |weights| weights[edge.index()] as u64)
    }

    /// Returns each edge's ends, in the order of its [`EdgeId`], and its length: its
    /// weight, or 1 without weights.
    pub(crate) fn edge_lengths(&self) -> impl Iterator<Item = ([NodeId; 2], u64)> + '_ {
        (self.edges().iter().enumerate())
            .map(|(position, &ends)| (ends, self.edge_length(EdgeId::new(position as u32))))
    }

    /// Returns the steps from `node` to each of its successors in the simple graph, in
    /// ascending order of the successor: both ways along an edge of a [`Graph`], and
    /// from source to target along an edge of a [`Digraph`].
    pub(crate) fn steps_from(&self, node: NodeId) -> impl Iterator<Item = Step<'_>> + '_ {
        let successors = self.topology.successors(node);
        successors.iter().enumerate().map(move |(index, &to)| {
            let edges = self.topology.successor_edges(node, index);
            let length = match self.weights {
                None => 1,
                Some(_) => (edges.iter().map(|&edge| self.edge_length(edge)).min())
                    .expect("a simple graph's entry stands for at least one edge"),
            };
            Step { to, length, edges }
        })
    }

    fn edges(&self) -> &[[NodeId; 2]] {
        match &self.topology {
            Topology::Undirected { graph, .. } => graph.edges(),
            Topology::Directed { graph, .. } => graph.edges(),
        }
    }
}

/// A step from one node to a successor in the simple graph of an [`Instance`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct Step<'a> {
    /// The successor.
    pub to: NodeId,
    /// The length of the lightest of the parallel edges.
    pub length: u64,
    /// The parallel edges between the two nodes, in ascending order, of any length.
    pub edges: &'a [EdgeId],
}

impl<'a> Topology<'a> {
    fn undirected(graph: &'a Graph) -> Self {
        Self::Undirected {
            graph,
            simple: SimpleGraph::new(graph),
        }
    }

    fn directed(graph: &'a Digraph) -> Self {
        Self::Directed {
            graph,
            simple: SimpleDigraph::new(graph),
        }
    }

    /// Returns the distinct successors of `node` other than itself, in ascending order.
    fn successors(&self, node: NodeId) -> &[NodeId] {
        match self {
            Self::Undirected { simple, .. } => simple.neighbours(node),
            Self::Directed { simple, .. } => simple.out_neighbours(node),
        }
    }

    /// Returns the input edges from `node` to `successors(node)[index]`.
    fn successor_edges(&self, node: NodeId, index: usize) -> &[EdgeId] {
        match self {
            Self::Undirected { simple, .. } => simple.parallel_edges(node, index),
            Self::Directed { simple, .. } => simple.out_parallel_edges(node, index),
        }
    }
}

/// Confirms that there is one weight per edge and that each is positive and finite.
fn confirm_weights(edges: u32, weights: &[i64]) -> Result<(), WeightError> {
    if weights.len() != edges as usize {
        return Err(WeightError::WeightCount {
            edges: edges as usize,
            weights: weights.len(),
        });
    }
    for (position, &weight) in weights.iter().enumerate() {
        let edge = EdgeId::new(position as u32);
        if weight <= 0 {
            return Err(WeightError::NonPositive { edge });
        }
        if weight == i64::MAX {
            return Err(WeightError::Infinite { edge });
        }
    }
    Ok(())
}

/// Maps the refusal of weights that [`confirm_weights`] has passed, from a source that
/// is a node, which can only be their range.
fn overflow_only(error: PathError) -> WeightError {
    match error {
        PathError::Overflow => WeightError::Overflow,
        other => unreachable!("confirmed weights and node 0 pass every other check, not {other:?}"),
    }
}

/// The reason weights could not make an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightError {
    /// The slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of this edge, the first refused, is zero or negative.
    NonPositive { edge: EdgeId },
    /// The weight of this edge, the first refused, is `i64::MAX`, which is infinity.
    Infinite { edge: EdgeId },
    /// The weights are so large that a sum of them could saturate, as
    /// [the module](self#weights) describes.
    Overflow,
}

impl Display for WeightError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::NonPositive { edge } => {
                write!(formatter, "edge {} has a weight that is not positive", edge.index())
            }
            Self::Infinite { edge } => write!(formatter, "edge {} has an infinite weight", edge.index()),
            Self::Overflow => write!(formatter, "the weights are so large that a distance could overflow"),
        }
    }
}

impl Error for WeightError {}

/// Returns the node of an undirected graph that the distance measures start from: the
/// one with the most distinct neighbours, and of those the lowest id, or `None` if there
/// is no node.
pub(crate) fn start_node(graph: &SimpleGraph) -> Option<NodeId> {
    (0..graph.node_count())
        .map(NodeId::new)
        .max_by_key(|&node| (graph.degree(node), Reverse(node)))
}

/// What a search from one source found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Reach {
    /// The node the source reaches farthest away, and of those the lowest id.
    pub farthest: NodeId,
    /// The distance to [`farthest`](Self::farthest), the largest finite distance from
    /// the source.
    pub eccentricity: u64,
    /// How many nodes the source reaches, itself included.
    pub reached: u32,
}

/// Marks a node that the last search did not reach.
const UNREACHED: u64 = u64::MAX;

/// The buffers of a search from one source and its last result, reused between searches.
///
/// Once it has searched an instance, a search of an instance with no more nodes and no
/// more edges allocates nothing. A search replaces the result before it.
#[derive(Debug, Clone, Default)]
pub(crate) struct SearchWorkspace {
    /// Each node's distance from the source, or [`UNREACHED`].
    distances: Vec<u64>,
    /// Each node's neighbour on a shortest path back to the source, if it has one.
    predecessors: Vec<Option<NodeId>>,
    /// The breadth-first queue: nodes in the order they were reached.
    queue: Vec<NodeId>,
    dijkstra: DijkstraWorkspace<i64>,
}

impl SearchWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds the distance from `source` to every node of `instance`. Without weights it
    /// searches breadth first over the simple graph, taking each node's neighbours in
    /// ascending order, and with weights it runs Dijkstra's algorithm over the graph.
    pub fn search(&mut self, instance: &Instance<'_>, source: NodeId) -> Reach {
        let nodes = instance.node_count() as usize;
        self.distances.clear();
        self.distances.resize(nodes, UNREACHED);
        self.predecessors.clear();
        self.predecessors.resize(nodes, None);
        match instance.weights {
            None => self.breadth_first(instance.topology(), source),
            Some(weights) => self.dijkstra(instance.topology(), weights, source),
        }
        self.reach()
    }

    /// Returns the distance from the last source to `node`, or `None` if it was not
    /// reached.
    pub fn distance(&self, node: NodeId) -> Option<u64> {
        Some(self.distances[node.index()]).filter(|&distance| distance != UNREACHED)
    }

    /// Returns the neighbour of `node` on a shortest path back to the last source, or
    /// `None` for the source and the nodes it did not reach.
    pub fn predecessor(&self, node: NodeId) -> Option<NodeId> {
        self.predecessors[node.index()]
    }

    fn breadth_first(&mut self, topology: &Topology<'_>, source: NodeId) {
        self.queue.clear();
        self.queue.reserve(self.distances.len());
        self.distances[source.index()] = 0;
        self.queue.push(source);
        let mut next = 0;
        while let Some(&node) = self.queue.get(next) {
            next += 1;
            let distance = self.distances[node.index()] + 1;
            for &neighbour in topology.successors(node) {
                if self.distances[neighbour.index()] == UNREACHED {
                    self.distances[neighbour.index()] = distance;
                    self.predecessors[neighbour.index()] = Some(node);
                    self.queue.push(neighbour);
                }
            }
        }
    }

    /// Runs Dijkstra's algorithm and copies its distances, and each parent edge as the
    /// node at its other end.
    fn dijkstra(&mut self, topology: &Topology<'_>, weights: &[i64], source: NodeId) {
        let (from_source, edges) = match topology {
            Topology::Undirected { graph, .. } => (
                single_source::Instance::undirected(graph, weights, source),
                graph.edges(),
            ),
            Topology::Directed { graph, .. } => {
                (single_source::Instance::directed(graph, weights, source), graph.edges())
            }
        };
        let from_source = from_source.expect("the instance's weights passed these checks for node 0");
        self.dijkstra
            .solve(&from_source)
            .expect("the instance's weights are positive");
        let found = self.dijkstra.distances().iter().zip(self.dijkstra.parents());
        for (node, (&distance, parent)) in found.enumerate() {
            if distance == i64::MAX {
                continue;
            }
            // A distance is below 2⁶² by the range rule, so it converts exactly.
            self.distances[node] = distance as u64;
            self.predecessors[node] = parent.map(|edge| {
                let [first, second] = edges[edge.index()];
                if second.index() == node { first } else { second }
            });
        }
    }

    /// Summarises the distances of the last search.
    fn reach(&self) -> Reach {
        let mut reach = Reach {
            farthest: NodeId::new(0),
            eccentricity: 0,
            reached: 0,
        };
        for (node, &distance) in self.distances.iter().enumerate() {
            if distance == UNREACHED {
                continue;
            }
            reach.reached += 1;
            if reach.reached == 1 || distance > reach.eccentricity {
                reach.farthest = NodeId::new(node as u32);
                reach.eccentricity = distance;
            }
        }
        reach
    }
}
