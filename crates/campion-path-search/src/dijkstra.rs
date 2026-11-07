//! Single-source shortest paths by Dijkstra's algorithm, on a [`Digraph`] or a [`Graph`]
//! with weights that are not negative.
//!
//! [`Instance::directed`] and [`Instance::undirected`] take a graph, a weight per
//! [`EdgeId`] and a source, and [`shortest_paths`] solves the instance. The result has a
//! distance and a parent edge per node, and the instance checks it without trusting the
//! search. Any [`Cost`] type serves:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::dijkstra::{Instance, shortest_paths};
//!
//! // The direct arc to node 2 is heavier than the way through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let weights = [10, 1, 1];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//!
//! let paths = shortest_paths(&instance);
//! assert_eq!(paths.distances, [0, 1, 2]);
//! assert_eq!(paths.parents, [None, Some(EdgeId::new(1)), Some(EdgeId::new(2))]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An edge of a [`Graph`] can be used in either direction, and an edge of a [`Digraph`]
//! from its source to its target only.
//!
//! - Weights must not be negative, which [`PathError::NegativeWeight`] reports. On `f64`,
//!   −0.0 is not below zero, so it is accepted.
//! - An infinite weight makes its edge absent, as everywhere in this crate.
//! - A node that the source cannot reach has an infinite distance and no parent.
//! - A self-loop can never shorten a path, so it needs no special case. Parallel edges
//!   are kept, each with its own id, and the lightest serves.
//! - A single node gives a distance of zero and no parent.
//!
//! The distances are a function of the input. Permuting the edges leaves every distance
//! unchanged, on `f64` too, because a distance is the least sum over a set of paths. The
//! parents are a function of the input too, but among tied paths the edge order decides
//! which one a parent follows: nodes settle in order of (distance, node id), each node's
//! arcs are tried in the graph's order, by head and then arc id, and a node keeps the
//! first edge that reached its final distance. So a repeated call returns the same
//! result.
//!
//! [`DijkstraWorkspace`] repeats a solve without allocating. This solve runs to
//! completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Dijkstra's algorithm with a [`FourAryHeap`] and lazy deletion, in O((n + m) log m)
//! time for n nodes and m edges. A node is pushed each time its distance improves, and a
//! copy that comes out of the heap with a distance above the node's current one is stale
//! and skipped. Weights are not negative, so a node's distance is final when it first
//! comes out, and each arc is relaxed once. Chen et al. found that a heap without
//! decrease-key wins in most cases.
//!
//! - E. W. Dijkstra, A note on two problems in connexion with graphs, Numerische
//!   Mathematik 1, 1959.
//! - D. B. Johnson, Priority queues with update and finding minimum spanning trees,
//!   Information Processing Letters 4, 1975.
//! - M. Chen, R. A. Chowdhury, V. Ramachandran, D. L. Roche and L. Tong, Priority queues
//!   and Dijkstra's algorithm, UTCS technical report TR-07-54, 2007.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so [`Instance::directed`] and [`Instance::undirected`]
//! refuse weights that could reach the end of the range, as [`PathError::Overflow`]. Let
//! W be the largest finite weight of any edge, self-loops and edges the source cannot
//! reach included, or zero if no weight is finite. Let k be 4n rounded up to a power of
//! two. Then kW must stay finite: on `i64` below `i64::MAX`, which is its infinity, and on
//! `f64` at most `f64::MAX`. So with three nodes, k is 16 and the largest `i64` weight
//! accepted is 2⁵⁹ − 1. On `f64`, `f64::MAX / 16.0` is accepted and the next value up is
//! refused.
//!
//! That rule keeps every sum of a solve, a check and the oracle finite:
//!
//! 1. A shortest distance is the weight of a simple path, at most (n − 1)W.
//! 2. On `f64`, a sum along a path adds at most n − 1 terms of at most W, rounding each
//!    time. With u = 2⁻⁵³ it is at most (n − 1)W(1 + u)ⁿ⁻¹, which is below 2nW because n is
//!    below 2³². So a distance plus a weight stays below kW.
//! 3. A check refuses a finite claimed distance above L = kW / 2, which is at least 2nW, so
//!    every true distance passes. Every value it adds a weight to is at most L, and
//!    L + W ≤ kW.
//!
//! The factor 4 rather than 2 is what keeps the bound on `f64` rigorous, and one rule
//! serves both types.
//!
//! The sum of the distances, which [`distance_sum`] gives, can reach about n²W / 2, which
//! this rule does not bound. So it is checked after a solve rather than refused on entry,
//! and [`distance_sum`] returns `None` if it overflows.
//!
//! # `f64`
//!
//! A solve adds the weights of a path from the source in path order, rounding each time.
//! On `f64` a returned distance is exactly the least such sum over all paths from the
//! source, so the result is optimal in the arithmetic it uses. That value can differ from
//! the exact real distance by rounding. It equals the exact distance when the weights are
//! integers and (n − 1)W is at most 2⁵³. There is no tolerance and no clamp.
//!
//! The rounding is monotone, which is what makes this work: a larger partial sum never
//! rounds to a smaller total. So the induction along a path in the next section holds in
//! the arithmetic of `f64`, and on `i64` every sum is exact.
//!
//! # Checking
//!
//! [`Instance::check_shortest_paths`] confirms distances and parents from the input alone.
//! It walks the edges rather than the search's adjacency, and shares nothing with the
//! search but the rule that an infinite weight makes its edge absent. It requires, in this
//! order:
//!
//! 1. A distance and a parent per node.
//! 2. Every distance infinite, or finite, not below zero and at most L.
//! 3. The source at distance zero, with no parent.
//! 4. Feasible potentials: no usable arc from a node at a finite distance leads to a node
//!    whose distance is above the tail's distance plus the weight. This also proves that
//!    the source cannot reach the nodes at infinite distance.
//! 5. Tight parents: every other node at a finite distance has a parent edge that enters
//!    it from a node at a finite distance, and its distance is that node's distance plus
//!    the weight. A node at infinite distance has no parent.
//! 6. No cycle among the parents. Zero weights allow a cycle of tight arcs whose distances
//!    are all too low, so tightness alone is not enough.
//!
//! Steps 3 and 4 give, by induction along any path from the source, that each claimed
//! distance is at most every path's sum. Steps 5 and 6 make each finite distance the sum
//! of a real path, the one its parents trace back to the source. So the claimed distances
//! are the shortest. On `i64` this is a proof. On `f64` it proves that the distances are
//! the least sums in the arithmetic of `f64`, as [its section](self#f64) says, and it
//! proves them exact when the weights and the claimed distances are integers and L + W is
//! at most 2⁵³.
//!
//! The [`SolutionChecker`](campion_core::SolutionChecker) implementation runs that check
//! and recomputes [`distance_sum`] as the cost.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::{ArcId, Digraph, EdgeId, FourAryHeap, Graph, NodeId};

mod check;

pub use check::Violation;

/// A graph with validated weights and a source, which is what a solve takes and what a
/// claimed result is checked against.
///
/// It borrows both, so one graph can serve many weightings and sources. The adapters in
/// `runner` use the file's owned `WeightedDigraph`, because a runner instance cannot
/// borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    network: Network<'a>,
    weights: &'a [C],
    source: NodeId,
    /// The largest finite distance a check accepts, which is L as
    /// [the module](self#range) defines it.
    distance_limit: C,
}

impl<'a, C: Cost> Instance<'a, C> {
    /// Prepares a solve on `graph`, whose edges run from source to target. It checks, in
    /// this order, that there is one weight per edge, that every weight is valid and not
    /// negative, that `source` is a node, and that the weights are in the range
    /// [the module](self#range) gives. It allocates nothing.
    pub fn directed(graph: &'a Digraph, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        Self::new(Network::Directed(graph), weights, source)
    }

    /// Prepares a solve on `graph`, whose edges run both ways, with the checks of
    /// [`directed`](Self::directed).
    pub fn undirected(graph: &'a Graph, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        Self::new(Network::Undirected(graph), weights, source)
    }

    fn new(network: Network<'a>, weights: &'a [C], source: NodeId) -> Result<Self, PathError> {
        let edges = network.edges().len();
        if weights.len() != edges {
            return Err(PathError::WeightCount {
                edges,
                weights: weights.len(),
            });
        }
        let edge_at = |position: usize| EdgeId::new(position as u32);
        if let Some(position) = weights.iter().position(|weight| !weight.is_valid()) {
            return Err(PathError::InvalidWeight {
                edge: edge_at(position),
            });
        }
        if let Some(position) = weights.iter().position(|&weight| weight < C::ZERO) {
            return Err(PathError::NegativeWeight {
                edge: edge_at(position),
            });
        }
        let nodes = network.node_count();
        if source.index() >= nodes as usize {
            return Err(PathError::UnknownSource { source, nodes });
        }
        let largest =
            weights
                .iter()
                .copied()
                .filter(|weight| !weight.is_infinite())
                .fold(
                    C::ZERO,
                    |largest, weight| if weight > largest { weight } else { largest },
                );
        let distance_limit = distance_limit(largest, nodes).ok_or(PathError::Overflow)?;
        Ok(Self {
            network,
            weights,
            source,
            distance_limit,
        })
    }

    pub(crate) fn network(&self) -> Network<'a> {
        self.network
    }

    pub(crate) fn weights(&self) -> &'a [C] {
        self.weights
    }

    pub(crate) fn source(&self) -> NodeId {
        self.source
    }

    pub(crate) fn distance_limit(&self) -> C {
        self.distance_limit
    }
}

/// Returns L = kW / 2 for the largest finite weight W of a graph of `nodes` nodes, or
/// `None` if kW is not finite, as [the module](self#range) defines k. Doubling is exact
/// on both cost types until it reaches infinity.
fn distance_limit<C: Cost>(largest: C, nodes: u32) -> Option<C> {
    let doublings = (4 * u64::from(nodes)).next_power_of_two().ilog2();
    let mut limit = largest;
    for _ in 1..doublings {
        limit = limit.plus(limit);
    }
    (!limit.plus(limit).is_infinite()).then_some(limit)
}

/// A graph of either kind, as the search, the check and the oracle see it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Network<'a> {
    Directed(&'a Digraph),
    Undirected(&'a Graph),
}

impl<'a> Network<'a> {
    pub(crate) fn node_count(self) -> u32 {
        match self {
            Self::Directed(graph) => graph.node_count(),
            Self::Undirected(graph) => graph.node_count(),
        }
    }

    pub(crate) fn edges(self) -> &'a [[NodeId; 2]] {
        match self {
            Self::Directed(graph) => graph.edges(),
            Self::Undirected(graph) => graph.edges(),
        }
    }

    /// Returns whether an edge runs from its first end to its second only.
    pub(crate) fn is_directed(self) -> bool {
        matches!(self, Self::Directed(_))
    }

    pub(crate) fn head(self, arc: ArcId) -> NodeId {
        match self {
            Self::Directed(graph) => graph.head(arc),
            Self::Undirected(graph) => graph.head(arc),
        }
    }

    /// Returns the arcs a path can take from `node`, sorted by head, then arc id.
    pub(crate) fn search_arcs(self, node: NodeId) -> &'a [ArcId] {
        match self {
            Self::Directed(graph) => graph.out_arcs(node),
            Self::Undirected(graph) => graph.arcs(node),
        }
    }

    /// Returns how many arcs the search can take in all: one per directed edge and two
    /// per undirected one.
    pub(crate) fn arc_count(self) -> usize {
        match self {
            Self::Directed(graph) => graph.edge_count() as usize,
            Self::Undirected(graph) => 2 * graph.edge_count() as usize,
        }
    }

    /// Returns the node from which `edge` enters `node`, or `None` if it cannot enter it.
    pub(crate) fn tail_entering(self, edge: EdgeId, node: NodeId) -> Option<NodeId> {
        let [first, second] = self.edges()[edge.index()];
        if second == node {
            Some(first)
        } else if first == node && !self.is_directed() {
            Some(second)
        } else {
            None
        }
    }
}

/// Finds the shortest paths from the instance's source to every node, up to rounding on
/// `f64` as the [module documentation](self#f64) says.
pub fn shortest_paths<C: Cost>(instance: &Instance<'_, C>) -> ShortestPaths<C> {
    let mut workspace = DijkstraWorkspace::new();
    workspace.solve(instance);
    ShortestPaths {
        distances: workspace.distances,
        parents: workspace.parents,
    }
}

/// The shortest paths from a source to every node. On `f64` each distance is the least
/// sum along a path in the arithmetic of `f64`, which can differ from the exact distance
/// by rounding, as the [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct ShortestPaths<C> {
    /// Each node's distance from the source, indexed by [`NodeId`], or infinity for a
    /// node the source cannot reach.
    pub distances: Vec<C>,
    /// Each node's parent edge, indexed by [`NodeId`]: the edge by which a shortest path
    /// enters it. Following parents back from a node traces a shortest path from the
    /// source. The source and the nodes it cannot reach have none.
    pub parents: Vec<Option<EdgeId>>,
}

/// The buffers of [`shortest_paths`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve with no more nodes and no more arcs to search
/// allocates nothing, whatever the weights. A directed edge gives one arc to search and
/// an undirected edge two. A result replaces the one before it, and before the first
/// solve the results are empty.
///
/// ```
/// use campion_graph::{Digraph, NodeId};
/// use campion_path_search::dijkstra::{DijkstraWorkspace, Instance};
///
/// let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
/// let mut workspace = DijkstraWorkspace::new();
///
/// workspace.solve(&Instance::directed(&graph, &[1, 1, 5], NodeId::new(0))?);
/// assert_eq!(workspace.distances(), [0, 1, 2]);
///
/// workspace.solve(&Instance::directed(&graph, &[1, 9, 5], NodeId::new(0))?);
/// assert_eq!(workspace.distances(), [0, 1, 5]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct DijkstraWorkspace<C> {
    distances: Vec<C>,
    parents: Vec<Option<EdgeId>>,
    /// Nodes with the distance they had when pushed. It is empty between solves.
    heap: FourAryHeap<(C, NodeId)>,
}

impl<C: Cost> Default for DijkstraWorkspace<C> {
    fn default() -> Self {
        Self {
            distances: Vec::new(),
            parents: Vec::new(),
            heap: FourAryHeap::new(),
        }
    }
}

impl<C: Cost> DijkstraWorkspace<C> {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`shortest_paths`] does, and replaces the previous result.
    pub fn solve(&mut self, instance: &Instance<'_, C>) {
        let network = instance.network;
        let nodes = network.node_count() as usize;
        self.distances.clear();
        self.distances.resize(nodes, C::INFINITY);
        self.parents.clear();
        self.parents.resize(nodes, None);
        // A push follows a strict improvement through an arc, and each arc is relaxed
        // once, so the source and one push per arc fill the heap at most.
        self.heap.reserve(network.arc_count() + 1);

        self.distances[instance.source.index()] = C::ZERO;
        self.heap.push((C::ZERO, instance.source));
        while let Some((distance, node)) = self.heap.pop() {
            if distance > self.distances[node.index()] {
                continue;
            }
            for &arc in network.search_arcs(node) {
                let weight = instance.weights[arc.edge().index()];
                if weight.is_infinite() {
                    continue;
                }
                let head = network.head(arc);
                let candidate = distance.plus(weight);
                if candidate < self.distances[head.index()] {
                    self.distances[head.index()] = candidate;
                    self.parents[head.index()] = Some(arc.edge());
                    self.heap.push((candidate, head));
                }
            }
        }
    }

    /// Returns each node's distance from the source, as [`ShortestPaths::distances`]
    /// defines it.
    pub fn distances(&self) -> &[C] {
        &self.distances
    }

    /// Returns each node's parent edge, as [`ShortestPaths::parents`] defines it.
    pub fn parents(&self) -> &[Option<EdgeId>] {
        &self.parents
    }
}

/// Returns the sum of the finite `distances`, which is the cost of a result, or `None` if
/// the sum overflows. On `i64` that includes a sum that lands exactly on `i64::MAX`, which
/// is infinity.
///
/// It adds in ascending node order, from zero. Every distance must be infinite or a
/// finite value not below zero, as a solve gives and a passed check confirms. Then the
/// partial sums never decrease, exactly on `i64` and by monotone rounding on `f64`, and
/// infinity absorbs every later sum, so a finite result shows that no addition
/// overflowed. On `f64` the sum is rounded in that order, and it is exact when the
/// distances are integers and every partial sum is at most 2⁵³.
pub fn distance_sum<C: Cost>(distances: &[C]) -> Option<C> {
    debug_assert!(
        distances
            .iter()
            .all(|&distance| distance.is_valid() && distance >= C::ZERO),
        "distances are infinite or finite and not below zero"
    );
    let sum = distances
        .iter()
        .filter(|distance| !distance.is_infinite())
        .fold(C::ZERO, |sum, &distance| sum.plus(distance));
    (!sum.is_infinite()).then_some(sum)
}

/// The reason an [`Instance`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// The slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of this edge is NaN or negative infinity.
    InvalidWeight { edge: EdgeId },
    /// The weight of this edge is below zero.
    NegativeWeight { edge: EdgeId },
    /// The graph has no node `source`.
    UnknownSource { source: NodeId, nodes: u32 },
    /// The weights are too large for the arithmetic to stay clear of saturation, as the
    /// [module documentation](self#range) describes.
    Overflow,
}

impl Display for PathError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::InvalidWeight { edge } => write!(formatter, "edge {} has an invalid weight", edge.index()),
            Self::NegativeWeight { edge } => write!(formatter, "edge {} has a negative weight", edge.index()),
            Self::UnknownSource { source, nodes } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes and no source {}",
                    source.index()
                )
            }
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for PathError {}
