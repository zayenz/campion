//! Repeated shortest-path queries between two nodes of a [`Digraph`] through a contraction
//! hierarchy, with `i64` weights that are not negative.
//!
//! [`ContractionHierarchy::build`] preprocesses a graph and its weights once. A
//! [`QueryWorkspace`] then answers each query between a source and a target with the
//! distance that Dijkstra's algorithm gives and a shortest path of original edges, and
//! [`check_query`] cross-checks an answer against a checked Dijkstra solve. On request,
//! [`QueryWorkspace::search_evidence`] searches the original graph for a potential or an
//! unreachable set that [`Instance::check_point_to_point`] confirms, as
//! [Checking and evidence](self#checking-and-evidence) describes:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace, check_query};
//! use campion_path_search::single_source::Instance;
//!
//! // A path 0 → 1 → 2 → 3 with a heavier arc from 0 straight to 3.
//! let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
//! let weights = [1, 1, 1, 5];
//! let hierarchy = ContractionHierarchy::build(&graph, &weights)?;
//!
//! let mut workspace = QueryWorkspace::new();
//! workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3))?;
//! assert_eq!(workspace.distance(), Some(3));
//! assert_eq!(workspace.path(), [EdgeId::new(0), EdgeId::new(1), EdgeId::new(2)]);
//!
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//! assert_eq!(check_query(&instance, NodeId::new(3), workspace.distance(), workspace.path()), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The hierarchy is static: it owns its data, and new weights need a new build. The graph
//! is directed, as road networks and DIMACS `p sp` files are, and a caller with an
//! undirected street adds an arc each way. As everywhere in this crate, an infinite
//! weight makes its edge absent. A self-loop can never shorten a path, so the build drops
//! it, and of parallel edges it keeps the lightest, the lower edge id on ties. A negative
//! weight is refused at build time.
//!
//! # Preprocessing
//!
//! The build follows Geisberger, Sanders, Schultes and Delling. It contracts the nodes one
//! at a time, in an order it chooses, on a private overlay of the graph that it can
//! change, because a [`Digraph`] is immutable. Contracting a node x removes it from the
//! overlay. For each pair of an arc u → x and an arc x → v, it then adds a shortcut
//! u → v of their summed weight, unless a witness search finds a path from u to v that
//! avoids x and is no longer. Where an arc u → v already exists, the shortcut replaces it
//! only if it is strictly lighter. Each node's rank is its place in the order.
//!
//! The order takes the node of least priority first, with ties to the lower node id. A
//! node's priority is its edge difference, the shortcuts its contraction would add less
//! its arcs on the overlay, plus the number of its neighbours already contracted, which
//! spreads the contractions over the graph. Priorities are integers. Contracting a node
//! changes its neighbours' priorities, so they are computed again then. Other priorities
//! can grow stale, so a node taken from the heap is priced again and contracted only if
//! it still has the least priority. Otherwise it goes back with its new one.
//!
//! The witness search is Dijkstra's algorithm on the overlay from u, which never enters x
//! and gives up on paths longer than the heaviest shortcut it could replace. It settles at
//! most `WITNESS_SETTLED_LIMIT` nodes, 500, and the count of shortcuts that sets a
//! priority comes from the same search that contraction runs. A search that gives up adds
//! a shortcut that may not be needed, which costs query time but never correctness.
//!
//! Every arc of the final overlays, original or shortcut, is stored at its end of lower
//! rank: an arc to a node of higher rank in the upward list of its tail, and an arc from a
//! node of higher rank in the downward list of its head.
//!
//! The build is deterministic. It uses no hashing, its witness limit is a fixed
//! constant, its heaps break ties by node id, and every list keeps the order of insertion,
//! which follows edge ids and the order of contraction. So the same graph and weights give
//! equal hierarchies.
//!
//! # Query
//!
//! A query searches upward from the source through the upward lists and backward from the
//! target through the downward lists, one step of each in turn. A shortest path has a node
//! of highest rank, so it climbs from the source and then descends to the target, and both
//! searches reach that node. A side stops once its least distance is no smaller than the
//! best sum found so far. The other side goes on, and once both have stopped the best sum
//! is the distance.
//!
//! Unpacking replaces each shortcut by the two arcs it came from, recursively, which gives
//! a walk of original edges whose weight is the distance. With zero weights that walk can
//! repeat a node, so each repeated node erases the loop since its first visit, which has
//! weight zero because the walk is a shortest one. The path is then simple, with at most
//! n − 1 edges and the same weight.
//!
//! [`QueryWorkspace`] is reused between queries. Once it has answered a query on a
//! hierarchy, a query on that hierarchy or a smaller one allocates nothing. Queries are
//! deterministic too: the sides alternate in a fixed order, heaps break ties by node id,
//! and the meeting node changes only for a strictly better sum.
//!
//! # Why `i64` only
//!
//! A shortcut stores the sum of two weights, and a query adds the distances of its two
//! searches, so the hierarchy groups the additions of a path differently from Dijkstra,
//! which adds in path order. On `i64` every sum is exact and the grouping does not matter.
//! On `f64` rounding would let a distance differ from Dijkstra's, and from the sum of its
//! own path in path order, so an answer could fail its own check. Callers with `f64`
//! weights that are integers can convert them.
//!
//! # Range
//!
//! The build applies the rule of [`single_source`](crate::single_source#range) and refuses
//! weights outside it as [`PathError::Overflow`]: with W the largest finite weight and k
//! 4n rounded up to a power of two, kW must be below `i64::MAX`. Let L = kW / 2, which is
//! at least 2nW. No shortest distance is above (n − 1)W, which is at most L.
//!
//! 1. A candidate shortcut above L is never needed, so the build drops it. A path
//!    u → x → v of weight above L ≥ dist(u, v) is not a shortest path from u to v, and the
//!    overlay distances between the nodes that remain need only shortest paths, because
//!    every part of a shortest path is one.
//! 2. So every arc of the overlay weighs at most L, and every candidate, the sum of two
//!    arcs, at most 2L = kW, which is finite.
//! 3. The witness search and the query drop any tentative distance above L, or above the
//!    witness search's bound, which is at most L. Every prefix of the upward half of a
//!    shortest path is at most its distance, so nothing a query needs is lost. Each sum
//!    of a distance and an arc is then at most 2L, and so is the sum of two distances
//!    where the searches meet.
//! 4. A shortcut weighs exactly the sum of its arcs, so an unpacked path weighs exactly
//!    the distance.
//!
//! # Checking and evidence
//!
//! [`check_query`] is a Dijkstra cross-check, not a certificate. It solves the instance
//! with [`dijkstra`](crate::dijkstra), checks that result, and compares the claimed
//! distance with it. It then confirms that a claimed path is a simple path of edges of
//! finite weight from the source to the target whose weights, added from zero in path
//! order, give the claimed distance. On `i64` a passed check proves the answer, but each
//! check repeats a full Dijkstra solve.
//!
//! The labels of a query cannot serve as a potential for
//! [`Instance::check_point_to_point`]. The forward labels are distances in the upward
//! graph and the backward labels distances in the downward graph. Neither search relaxes
//! an original arc into a node of lower rank, nor an arc between nodes that neither side
//! settled, and a shortcut is not an original arc. So the labels can break
//! p(v) − p(u) ≤ w on an original arc u → v, which a potential must meet on every arc.
//!
//! [`QueryWorkspace::search_evidence`] builds the evidence from a search of its own. It
//! runs Dijkstra's algorithm on the original graph from the source and stops when the
//! target settles, as an [`AStarWorkspace`](crate::astar::AStarWorkspace) with a heuristic
//! of zero. With l(v) a node's label when the search stops and D the distance, the
//! potential is min(l(v), D). For `None` the unreachable set is the nodes the search
//! reached. The [A* evidence](crate::astar#evidence) section proves both with h = 0. The
//! search reads only the instance, never the hierarchy or its answer, so a wrong answer
//! fails the check.
//!
//! That search costs up to a full Dijkstra solve, far more than a query through the
//! hierarchy, so it runs only when a caller asks for it. The check that follows takes
//! O(n + m) time and runs no search:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
//! use campion_path_search::single_source::{Instance, PointToPointEvidence};
//!
//! // Node 2 has an arc to node 0 but none from it.
//! let graph = Digraph::from_edges(3, &[0, 2], &[1, 0])?;
//! let weights = [4, 1];
//! let hierarchy = ContractionHierarchy::build(&graph, &weights)?;
//! let mut workspace = QueryWorkspace::new();
//! workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2))?;
//! assert_eq!(workspace.distance(), None);
//!
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//! let mut evidence = PointToPointEvidence::default();
//! workspace.search_evidence(&instance, &mut evidence)?;
//! assert_eq!(evidence, PointToPointEvidence::UnreachableSet(vec![true, true, false]));
//! assert_eq!(instance.check_point_to_point(NodeId::new(2), None, &[], &evidence), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # References
//!
//! - R. Geisberger, P. Sanders, D. Schultes and D. Delling, Contraction hierarchies: faster
//!   and simpler hierarchical routing in road networks, WEA 2008, LNCS 5038.
//! - The `fast_paths` crate by A. Ebner, MIT OR Apache-2.0, was read for its parameters.
//!   No code was copied.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, EdgeId, NodeId};

use crate::dijkstra::NegativeWeight;
use crate::single_source::{Instance, Network, PathError};

mod check;
mod contraction;
mod query;

pub use check::{QueryViolation, check_query};
pub use query::{QueryWorkspace, UnknownNode};

/// A graph preprocessed for fast shortest-path queries between two nodes, which a
/// [`QueryWorkspace`] answers.
///
/// It owns its data and borrows nothing, so it outlives the graph it came from. Equal
/// inputs give equal hierarchies, as the [module documentation](self#preprocessing) says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractionHierarchy {
    /// The largest distance a search keeps, L as [the module](self#range) defines it.
    distance_limit: i64,
    /// Every arc the build created, original or shortcut, indexed by arc id.
    arcs: Vec<HierarchyArc>,
    /// The arcs from each node to nodes of higher rank, which the source's side searches.
    upward: SearchGraph,
    /// The arcs into each node from nodes of higher rank, which the target's side searches
    /// backwards.
    downward: SearchGraph,
}

impl ContractionHierarchy {
    /// Preprocesses `graph`, with one weight per edge. It checks, in this order, that there
    /// is one weight per edge, that every weight is valid, that the weights are in
    /// [range](self#range), and that none is negative.
    pub fn build(graph: &Digraph, weights: &[i64]) -> Result<Self, HierarchyError> {
        // Only the checks, the range limit and the scan for negative weights are used, so
        // the source this instance would need stays unset.
        let instance = Instance::for_every_source(Network::Directed(graph), weights)?;
        if let Some(edge) = instance.first_negative_edge() {
            return Err(NegativeWeight { edge }.into());
        }
        contraction::contract(graph, weights, instance.distance_limit())
    }

    /// Returns how many nodes the graph has.
    pub fn node_count(&self) -> u32 {
        self.upward.node_count()
    }

    /// Returns how many arcs of the hierarchy are shortcuts, and so stand for a path of
    /// two or more original edges.
    pub fn shortcut_count(&self) -> usize {
        self.arcs
            .iter()
            .filter(|arc| matches!(arc.origin, Origin::Shortcut { .. }))
            .count()
    }

    /// Returns how many bytes the hierarchy's arrays reserve on the heap, by their
    /// capacity. The build's working overlay is freed by the time it returns, so this is
    /// what a built hierarchy keeps.
    pub fn heap_bytes(&self) -> usize {
        self.arcs.capacity() * size_of::<HierarchyArc>() + self.upward.heap_bytes() + self.downward.heap_bytes()
    }
}

/// An arc of the hierarchy, from `tail` to `head`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HierarchyArc {
    tail: NodeId,
    head: NodeId,
    weight: i64,
    origin: Origin,
}

/// What an arc of the hierarchy stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// An edge of the graph.
    Edge(EdgeId),
    /// The arc `first` from the tail to a contracted node x, then the arc `second` from x
    /// to the head, both arc ids. Their weights add up to the shortcut's.
    Shortcut { first: u32, second: u32 },
}

/// The arcs a search can take from each node, in compressed rows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct SearchGraph {
    /// Where each node's arcs start in `arcs`, with one more entry for the end.
    starts: Vec<u32>,
    arcs: Vec<SearchArc>,
}

impl SearchGraph {
    fn node_count(&self) -> u32 {
        (self.starts.len() - 1) as u32
    }

    fn arcs(&self, node: NodeId) -> &[SearchArc] {
        let start = self.starts[node.index()] as usize;
        let end = self.starts[node.index() + 1] as usize;
        &self.arcs[start..end]
    }

    fn heap_bytes(&self) -> usize {
        self.starts.capacity() * size_of::<u32>() + self.arcs.capacity() * size_of::<SearchArc>()
    }
}

/// An arc as a search takes it: to `node`, at `weight`, standing for hierarchy arc `arc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SearchArc {
    node: NodeId,
    weight: i64,
    arc: u32,
}

/// The reason a [`ContractionHierarchy`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HierarchyError {
    /// The weights fail the checks of a [`single_source`](crate::single_source) instance.
    Path(PathError),
    /// A weight is below zero.
    NegativeWeight(NegativeWeight),
    /// The hierarchy would need more than `u32::MAX` arcs, original and shortcut together.
    TooManyArcs,
}

impl From<PathError> for HierarchyError {
    fn from(error: PathError) -> Self {
        Self::Path(error)
    }
}

impl From<NegativeWeight> for HierarchyError {
    fn from(error: NegativeWeight) -> Self {
        Self::NegativeWeight(error)
    }
}

impl Display for HierarchyError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(error) => error.fmt(formatter),
            Self::NegativeWeight(error) => error.fmt(formatter),
            Self::TooManyArcs => write!(formatter, "the hierarchy would need more than {} arcs", u32::MAX),
        }
    }
}

impl Error for HierarchyError {}
