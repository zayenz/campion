//! Single-source shortest paths by Dijkstra's algorithm, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) with weights
//! that are not negative.
//!
//! [`shortest_paths`] solves an [`Instance`] of [`single_source`](crate::single_source),
//! which holds the graph, a weight per [`EdgeId`] and the source. The result has a
//! distance and a parent edge per node, and the instance checks it without trusting the
//! search. Any [`Cost`] type serves:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::dijkstra::shortest_paths;
//! use campion_path_search::single_source::Instance;
//!
//! // The direct arc to node 2 is heavier than the way through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let weights = [10_i64, 1, 1];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//!
//! let paths = shortest_paths(&instance)?;
//! assert_eq!(paths.distances, [0, 1, 2]);
//! assert_eq!(paths.parents, [None, Some(EdgeId::new(1)), Some(EdgeId::new(2))]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [module documentation of `single_source`](crate::single_source) describes the
//! instance, its range rule, rounding on `f64` and the check. Here:
//!
//! - Weights must not be negative, which [`NegativeWeight`] reports. On `f64`, −0.0 is
//!   not below zero, so it is accepted. [`bellman_ford`](crate::bellman_ford) takes
//!   negative weights.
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
//! # `f64`
//!
//! A returned distance is the least sum along a path in the arithmetic of `f64`, as
//! [`single_source`](crate::single_source#f64) explains. With weights that are not
//! negative, it equals the exact distance when the weights are integers and (n − 1)W is at
//! most 2⁵³, with W the largest finite weight.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::{EdgeId, FourAryHeap, NodeId};

use crate::single_source::{Instance, ShortestPaths};

/// Finds the shortest paths from the instance's source to every node, up to rounding on
/// `f64` as the [module documentation](self#f64) says, or returns [`NegativeWeight`] if
/// a weight is below zero.
pub fn shortest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<ShortestPaths<C>, NegativeWeight> {
    let mut workspace = DijkstraWorkspace::new();
    workspace.solve(instance)?;
    Ok(ShortestPaths {
        distances: workspace.distances,
        parents: workspace.parents,
    })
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
/// use campion_path_search::dijkstra::DijkstraWorkspace;
/// use campion_path_search::single_source::Instance;
///
/// let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
/// let mut workspace = DijkstraWorkspace::new();
///
/// workspace.solve(&Instance::directed(&graph, &[1_i64, 1, 5], NodeId::new(0))?)?;
/// assert_eq!(workspace.distances(), [0, 1, 2]);
///
/// workspace.solve(&Instance::directed(&graph, &[1_i64, 9, 5], NodeId::new(0))?)?;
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

impl<C: Cost + Copy> Default for DijkstraWorkspace<C> {
    fn default() -> Self {
        Self {
            distances: Vec::new(),
            parents: Vec::new(),
            heap: FourAryHeap::new(),
        }
    }
}

impl<C: Cost + Copy> DijkstraWorkspace<C> {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`shortest_paths`] does, and replaces the previous result.
    /// An instance with a negative weight leaves the previous result in place.
    pub fn solve(&mut self, instance: &Instance<'_, C>) -> Result<(), NegativeWeight> {
        if let Some(edge) = instance.first_negative_edge() {
            return Err(NegativeWeight { edge });
        }
        let network = instance.network();
        let nodes = network.node_count() as usize;
        self.distances.clear();
        self.distances.resize(nodes, C::INFINITY);
        self.parents.clear();
        self.parents.resize(nodes, None);
        // A push follows a strict improvement through an arc, and each arc is relaxed
        // once, so the source and one push per arc fill the heap at most.
        self.heap.reserve(network.arc_count() + 1);

        let source = instance.source();
        self.distances[source.index()] = C::ZERO;
        self.heap.push((C::ZERO, source));
        while let Some((distance, node)) = self.heap.pop() {
            if distance > self.distances[node.index()] {
                continue;
            }
            for &arc in network.search_arcs(node) {
                let weight = instance.weights()[arc.edge().index()];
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
        Ok(())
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

/// The reason Dijkstra's algorithm refused an [`Instance`]: the weight of this edge is
/// below zero, and it is the first such edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NegativeWeight {
    pub edge: EdgeId,
}

impl Display for NegativeWeight {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "edge {} has a negative weight", self.edge.index())
    }
}

impl Error for NegativeWeight {}
