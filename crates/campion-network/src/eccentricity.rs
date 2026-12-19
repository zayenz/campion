//! Every node's eccentricity, its largest distance to another node, by Takes-Kosters
//! bounding on a [`Graph`](campion_graph::Graph), and by a search from every node on a
//! [`Digraph`](campion_graph::Digraph), with the radius, the centre and the periphery
//! that follow from them.
//!
//! [`solve`] takes a [`distance::Instance`](crate::distance::Instance), with or without
//! weights, and returns the [`Eccentricities`] with the nodes it searched from, which
//! [`Instance::check_eccentricities`] confirms without trusting the solve:
//!
//! ```
//! use campion_graph::{Graph, NodeId};
//! use campion_network::distance::Instance;
//! use campion_network::eccentricity;
//!
//! // A path of four nodes with a triangle hanging off node 2.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 2, 3], &[1, 2, 3, 4, 4])?;
//!
//! let found = eccentricity::solve(&Instance::undirected(&graph))?;
//! assert_eq!(found.as_slice(), [3, 2, 2, 3, 3]);
//! assert_eq!((found.radius()?, found.diameter()?), (2, 3));
//! assert_eq!(found.centre().collect::<Vec<_>>(), [NodeId::new(1), NodeId::new(2)]);
//! assert_eq!(found.periphery().count(), 3);
//! assert_eq!(Instance::undirected(&graph).check_eccentricities(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Distances are those of [the distance module](crate::distance#multigraphs): self-loops
//! never help, and parallel edges count once without weights and by the lightest with
//! weights. On a digraph a node's eccentricity is its out-eccentricity, its largest
//! distance to another node.
//!
//! - A graph must be connected, or [`EccentricityError::Disconnected`], and a digraph
//!   strongly connected, or [`EccentricityError::NotStronglyConnected`], because some
//!   eccentricity is infinite otherwise.
//! - An empty graph has no eccentricities, so its centre and periphery are empty, and its
//!   radius and diameter are [`EmptyGraph`].
//!
//! [`EccentricityWorkspace`] repeats a solve without allocating. The solve runs to
//! completion, so it takes no limits.
//!
//! # The algorithms
//!
//! On a [`Graph`](campion_graph::Graph), the bounding of Takes and Kosters (Computing the
//! eccentricity distribution of large graphs, Algorithms 6(1), 2013,
//! <https://doi.org/10.3390/a6010100>), in the form of NetworkX's `extrema_bounding`.
//! Every node starts with the bounds 0 and infinity, and is a candidate while they differ.
//! A search from a node v with eccentricity e(v) tightens the bounds of every candidate w
//! by the triangle inequality, which holds with weights too:
//!
//! - e(w) is at least max(d(v, w), e(v) − d(v, w));
//! - e(w) is at most e(v) + d(v, w).
//!
//! The search settles v itself, at distance 0, so each search removes one candidate at
//! least, and the solve ends when none is left, with every bound exact. It starts from the
//! node of most distinct neighbours, and of those the lowest id. It then alternates
//! between the candidate of the largest upper bound and the candidate of the smallest
//! lower bound, a tie going to the most distinct neighbours and then to the lowest id, so
//! the result and the searches are a function of the input. Every search is a breadth-first
//! search, or Dijkstra's algorithm with weights. The worst case is a search from every
//! node, O(nm) time without weights, but on real-world graphs the bounds usually settle
//! most nodes after a few searches.
//!
//! On a [`Digraph`](campion_graph::Digraph) the triangle inequality bounds distances from
//! v but not to it, so the solve searches from every node in ascending id order, in O(nm)
//! time without weights.
//!
//! # The check
//!
//! [`Eccentricities::sources`] lists the nodes the solve searched from, in order.
//! [`Instance::check_eccentricities`] searches from each of them on a graph, tightens the
//! bounds by the same triangle inequality in its own loop, and then searches from every
//! node whose bounds still differ, so every bound it ends with is exact. On a digraph it
//! searches from every node. It shares only the single-source search with [`solve`], so a
//! wrong or short source list costs it searches but cannot make a wrong result pass.

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{NodeId, SimpleGraph};

use crate::distance::{Instance, SearchWorkspace, Topology, start_node};

mod check;

pub use check::EccentricityViolation;

/// Finds the eccentricity of every node of `instance`, or returns why some is infinite.
pub fn solve(instance: &Instance<'_>) -> Result<Eccentricities, EccentricityError> {
    let mut workspace = EccentricityWorkspace::new();
    workspace.solve(instance)?;
    Ok(workspace.eccentricities)
}

/// Each node's eccentricity, its largest distance to another node, and the nodes the
/// solve searched from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Eccentricities {
    /// The eccentricity of node v at index v.
    by_node: Vec<u64>,
    /// The sources of the solve's searches, in the order it searched them.
    sources: Vec<NodeId>,
}

impl Eccentricities {
    /// Creates eccentricities from each node's value, indexed by node id, and the nodes
    /// searched from, such as a result from elsewhere for
    /// [`Instance::check_eccentricities`] to confirm.
    pub fn new(by_node: Vec<u64>, sources: Vec<NodeId>) -> Self {
        Self { by_node, sources }
    }

    /// Returns the eccentricity of each node, indexed by node id.
    pub fn as_slice(&self) -> &[u64] {
        &self.by_node
    }

    /// Returns the eccentricity of `node`. Panics if it is not a node.
    pub fn of(&self, node: NodeId) -> u64 {
        self.by_node[node.index()]
    }

    /// Returns the nodes the solve searched from, in the order it searched them: the
    /// bounding's sources on a graph, and every node on a digraph.
    pub fn sources(&self) -> &[NodeId] {
        &self.sources
    }

    /// Returns the radius, the smallest eccentricity.
    pub fn radius(&self) -> Result<u64, EmptyGraph> {
        self.by_node.iter().copied().min().ok_or(EmptyGraph)
    }

    /// Returns the diameter, the largest eccentricity.
    pub fn diameter(&self) -> Result<u64, EmptyGraph> {
        self.by_node.iter().copied().max().ok_or(EmptyGraph)
    }

    /// Returns the centre, the nodes whose eccentricity is the radius, in ascending id
    /// order. It is empty for an empty graph.
    pub fn centre(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes_with(self.radius().ok())
    }

    /// Returns the periphery, the nodes whose eccentricity is the diameter, in ascending
    /// id order. It is empty for an empty graph.
    pub fn periphery(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes_with(self.diameter().ok())
    }

    /// Returns the nodes whose eccentricity is `target`, none if it is `None`.
    fn nodes_with(&self, target: Option<u64>) -> impl Iterator<Item = NodeId> + '_ {
        (self.by_node.iter().enumerate())
            .filter(move |&(_, &eccentricity)| Some(eccentricity) == target)
            .map(|(node, _)| NodeId::new(node as u32))
    }
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance of the same kind, graph or
/// digraph, unweighted or weighted, with no more nodes and no more edges, allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct EccentricityWorkspace {
    search: SearchWorkspace,
    /// Each node's upper bound on its eccentricity, during the bounding of a graph.
    upper_bounds: Vec<u64>,
    /// The nodes whose bounds still differ, in ascending id order.
    candidates: Vec<NodeId>,
    /// The result, which holds each node's lower bound during the bounding of a graph, and
    /// the sources searched so far.
    eccentricities: Eccentricities,
}

/// Which bound picks the next node to search from.
#[derive(Debug, Clone, Copy)]
enum Pick {
    LargestUpperBound,
    SmallestLowerBound,
}

impl EccentricityWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`solve`] does, and returns the result, which replaces the
    /// previous one.
    pub fn solve(&mut self, instance: &Instance<'_>) -> Result<&Eccentricities, EccentricityError> {
        // Every source is a distinct node, so room for one per node keeps a warm solve
        // from allocating when it needs more searches than the solves before it.
        self.eccentricities.sources.clear();
        self.eccentricities.sources.reserve(instance.node_count() as usize);
        match instance.topology() {
            Topology::Undirected { simple, .. } => self.bound_eccentricities(instance, simple)?,
            Topology::Directed { .. } => self.search_every_node(instance)?,
        }
        Ok(&self.eccentricities)
    }

    /// Runs the Takes-Kosters bounding on a graph whose simple graph is `simple`.
    fn bound_eccentricities(&mut self, instance: &Instance<'_>, simple: &SimpleGraph) -> Result<(), EccentricityError> {
        let nodes = instance.node_count();
        let lower_bounds = &mut self.eccentricities.by_node;
        lower_bounds.clear();
        lower_bounds.resize(nodes as usize, 0);
        self.upper_bounds.clear();
        self.upper_bounds.resize(nodes as usize, u64::MAX);
        self.candidates.clear();
        self.candidates.extend((0..nodes).map(NodeId::new));

        let Some(mut source) = start_node(simple) else {
            return Ok(());
        };
        let mut pick = Pick::LargestUpperBound;
        loop {
            self.eccentricities.sources.push(source);
            let reach = self.search.search(instance, source);
            if reach.reached < nodes {
                return Err(EccentricityError::Disconnected);
            }
            self.tighten_bounds(reach.eccentricity);
            if self.candidates.is_empty() {
                return Ok(());
            }
            source = self.next_source(simple, pick);
            pick = match pick {
                Pick::LargestUpperBound => Pick::SmallestLowerBound,
                Pick::SmallestLowerBound => Pick::LargestUpperBound,
            };
        }
    }

    /// Tightens the bounds of every candidate by the last search, from a source of
    /// `eccentricity` that reached every node, and drops the candidates it settles.
    fn tighten_bounds(&mut self, eccentricity: u64) {
        let search = &self.search;
        let lower_bounds = &mut self.eccentricities.by_node;
        let upper_bounds = &mut self.upper_bounds;
        self.candidates.retain(|&node| {
            let distance = search.distance(node).expect("the search reached every node");
            let (lower, upper) = (&mut lower_bounds[node.index()], &mut upper_bounds[node.index()]);
            // The source's eccentricity is its largest distance, so the difference is not
            // negative, and every distance is below 2⁶², so the sum cannot overflow.
            *lower = (*lower).max(distance).max(eccentricity - distance);
            *upper = (*upper).min(eccentricity + distance);
            lower < upper
        });
    }

    /// Returns the candidate that `pick` chooses, a tie going to the most distinct
    /// neighbours and then to the lowest id.
    fn next_source(&self, simple: &SimpleGraph, pick: Pick) -> NodeId {
        let candidates = self.candidates.iter().copied();
        let (lower_bounds, upper_bounds) = (&self.eccentricities.by_node, &self.upper_bounds);
        let chosen = match pick {
            Pick::LargestUpperBound => {
                candidates.max_by_key(|&node| (upper_bounds[node.index()], simple.degree(node), Reverse(node)))
            }
            Pick::SmallestLowerBound => {
                candidates.min_by_key(|&node| (lower_bounds[node.index()], Reverse(simple.degree(node)), node))
            }
        };
        chosen.expect("the bounding continues while a candidate is left")
    }

    /// Searches from every node of a digraph and keeps each eccentricity.
    fn search_every_node(&mut self, instance: &Instance<'_>) -> Result<(), EccentricityError> {
        let nodes = instance.node_count();
        self.eccentricities.by_node.clear();
        for source in (0..nodes).map(NodeId::new) {
            self.eccentricities.sources.push(source);
            let reach = self.search.search(instance, source);
            if reach.reached < nodes {
                return Err(EccentricityError::NotStronglyConnected);
            }
            self.eccentricities.by_node.push(reach.eccentricity);
        }
        Ok(())
    }
}

/// The reason some node's eccentricity is infinite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EccentricityError {
    /// Some node of a [`Graph`](campion_graph::Graph) cannot reach another.
    Disconnected,
    /// Some node of a [`Digraph`](campion_graph::Digraph) cannot reach another.
    NotStronglyConnected,
}

impl Display for EccentricityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => write!(
                formatter,
                "the graph is not connected, so some eccentricity is infinite"
            ),
            Self::NotStronglyConnected => write!(
                formatter,
                "the digraph is not strongly connected, so some eccentricity is infinite"
            ),
        }
    }
}

impl Error for EccentricityError {}

/// The graph has no node, so it has no radius and no diameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyGraph;

impl Display for EmptyGraph {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the graph has no node, so it has no radius and no diameter")
    }
}

impl Error for EmptyGraph {}
