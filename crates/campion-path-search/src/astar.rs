//! A shortest path between two nodes by A* search, guided by a consistent heuristic, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) with `i64`
//! weights that are not negative.
//!
//! An [`AStarWorkspace`] answers a query for an [`Instance`] of
//! [`single_source`](crate::single_source), which holds the graph, the weights and the
//! source, a target, and a heuristic value per node. The answer is the distance that
//! Dijkstra's algorithm gives and a shortest path of edge ids, which
//! [`check_query`](crate::contraction_hierarchy::check_query) confirms:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::astar::AStarWorkspace;
//! use campion_path_search::contraction_hierarchy::check_query;
//! use campion_path_search::single_source::Instance;
//!
//! // The direct arc 0 → 2 is heavier than the way through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;
//! // A lower bound on each node's distance to node 2.
//! let heuristic = [2, 1, 0];
//!
//! let mut workspace = AStarWorkspace::new();
//! workspace.query(&instance, NodeId::new(2), &heuristic)?;
//! assert_eq!(workspace.distance(), Some(2));
//! assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);
//! assert_eq!(check_query(&instance, NodeId::new(2), workspace.distance(), workspace.path()), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The heuristic
//!
//! The heuristic h estimates each node's distance to the target, one value per node. It
//! must be consistent: h(u) ≤ w(u, v) + h(v) for every arc u → v of finite weight w, in
//! both directions for an edge of a [`Graph`](campion_graph::Graph). Every value must be
//! between zero and 2⁶² − 1, half of `i64::MAX`, as [the range](self#why-i64-only-and-the-range)
//! explains. A
//! heuristic of zero everywhere is consistent, and A* is then Dijkstra's algorithm stopped
//! at the target.
//!
//! Before it searches, a query checks every arc of the graph, in O(n + m) time, and refuses
//! the first that breaks consistency as [`AStarError::InconsistentHeuristic`]. The search
//! stops at the target and leaves most arcs unseen, so a check of only the arcs it relaxed
//! could pass a heuristic that misleads another query. An admissible heuristic that is not
//! consistent is refused too: with it, A* would have to settle nodes again.
//!
//! # The algorithm
//!
//! A* search orders the nodes by their distance from the source plus their heuristic, with
//! a [`FourAryHeap`] and lazy deletion, and stops when the target comes out of the heap.
//! It is Dijkstra's algorithm on the reduced weights w(u, v) − h(u) + h(v), which
//! consistency makes non-negative, so a node's distance is final when it first comes out,
//! and the target's is the distance. It takes O((n + m) log m) time in the worst case,
//! and a heuristic close to the true distances settles fewer nodes. As in
//! [`dijkstra`](crate::dijkstra), ties go to the lower node id and each node keeps the
//! first edge that reached its final distance, so a repeated query returns the same path.
//!
//! An infinite weight makes its edge absent, and a target the source cannot reach has no
//! distance and an empty path. A query from a node to itself has distance zero.
//!
//! # Why `i64` only and the range
//!
//! A* compares sums of a distance and a heuristic value, so on `f64` rounding could order
//! two nodes differently from their exact values and settle a node too early. On `i64`
//! every sum is exact. The instance applies the [range rule](crate::single_source#range),
//! and a search drops any tentative distance above its bound L, which no shortest distance
//! exceeds. L is below half of `i64::MAX`, so a distance and a heuristic value of at most
//! 2⁶² − 1 sum to less than `i64::MAX`, which is infinity. The bound on the heuristic does
//! not depend on the weights, so a heuristic far above every distance is checked for
//! consistency rather than refused for its size.
//!
//! - P. E. Hart, N. J. Nilsson and B. Raphael, A formal basis for the heuristic
//!   determination of minimum cost paths, IEEE Transactions on Systems Science and
//!   Cybernetics 4(2), 1968.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, FourAryHeap, NodeId};

use crate::dijkstra::NegativeWeight;
use crate::labels::Labels;
use crate::single_source::Instance;

/// The largest heuristic value, half of `i64::MAX`, so that a distance of at most L plus a
/// heuristic value stays below infinity.
const HEURISTIC_LIMIT: i64 = i64::MAX / 2;

/// The buffers of an A* query and its last answer, reused between queries.
///
/// Once it has answered a query, a query on a graph with no more nodes and no more arcs to
/// search allocates nothing. A directed edge gives one arc to search and an undirected edge
/// two. An answer replaces the one before it, and a refused query leaves it in place.
#[derive(Debug, Clone, Default)]
pub struct AStarWorkspace {
    labels: Labels,
    /// Nodes keyed by their distance plus their heuristic value when pushed.
    heap: FourAryHeap<(i64, NodeId)>,
    distance: Option<i64>,
    path: Vec<EdgeId>,
}

impl AStarWorkspace {
    /// Creates a workspace with no buffers yet and no answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a shortest path from the instance's source to `target`, guided by `heuristic`,
    /// and replaces the previous answer with it. It checks, in this order, that no weight
    /// is negative, that `target` is a node, that there is one heuristic value per node,
    /// that each is in range, and that the heuristic is consistent on every arc, as the
    /// [module documentation](self#the-heuristic) says.
    pub fn query(&mut self, instance: &Instance<'_, i64>, target: NodeId, heuristic: &[i64]) -> Result<(), AStarError> {
        confirm_query(instance, target, heuristic)?;
        let network = instance.network();
        self.labels.reset(network.node_count() as usize);
        // A push follows a strict improvement through an arc, and with a consistent
        // heuristic each arc is relaxed once, so the source and one push per arc fill the
        // heap at most.
        self.heap.clear();
        self.heap.reserve(network.arc_count() + 1);
        self.path.clear();
        self.path.reserve(network.node_count() as usize);

        self.distance = self.search(instance, target, heuristic);
        if self.distance.is_some() {
            self.labels.trace_forward(network, target, &mut self.path);
        }
        Ok(())
    }

    /// Returns the distance of the last answer, or `None` if its target is unreachable or
    /// there has been no query yet.
    pub fn distance(&self) -> Option<i64> {
        self.distance
    }

    /// Returns the edges of the last answer's path, from the source to the target. It is a
    /// simple path whose weights add up to the distance, and it is empty if the distance is
    /// `None` or the source is the target.
    pub fn path(&self) -> &[EdgeId] {
        &self.path
    }

    /// Runs the search until the target settles, and returns its distance, or `None` if the
    /// source cannot reach it.
    fn search(&mut self, instance: &Instance<'_, i64>, target: NodeId, heuristic: &[i64]) -> Option<i64> {
        let network = instance.network();
        let limit = instance.distance_limit();
        let source = instance.source();
        self.labels.improve(source, 0, None);
        self.heap.push((heuristic[source.index()], source));
        while let Some((key, node)) = self.heap.pop() {
            let distance = self.labels.distance(node);
            if key > distance + heuristic[node.index()] {
                continue;
            }
            if node == target {
                return Some(distance);
            }
            for &arc in network.search_arcs(node) {
                let weight = instance.weights()[arc.edge().index()];
                if weight == i64::MAX {
                    continue;
                }
                let head = network.head(arc);
                let candidate = distance + weight;
                if candidate > limit || candidate >= self.labels.distance(head) {
                    continue;
                }
                self.labels.improve(head, candidate, Some(arc.edge()));
                self.heap.push((candidate + heuristic[head.index()], head));
            }
        }
        None
    }
}

/// Confirms that the instance, `target` and `heuristic` make a query A* can answer, in the
/// order that [`AStarWorkspace::query`] gives.
fn confirm_query(instance: &Instance<'_, i64>, target: NodeId, heuristic: &[i64]) -> Result<(), AStarError> {
    if let Some(edge) = instance.first_negative_edge() {
        return Err(NegativeWeight { edge }.into());
    }
    let network = instance.network();
    let nodes = network.node_count();
    if target.index() >= nodes as usize {
        return Err(AStarError::UnknownTarget { target, nodes });
    }
    if heuristic.len() != nodes as usize {
        return Err(AStarError::HeuristicCount {
            nodes,
            values: heuristic.len(),
        });
    }
    if let Some(node) = heuristic
        .iter()
        .position(|&value| !(0..=HEURISTIC_LIMIT).contains(&value))
    {
        return Err(AStarError::HeuristicOutOfRange {
            node: NodeId::new(node as u32),
        });
    }

    let breaks_consistency =
        |tail: NodeId, head: NodeId, weight: i64| heuristic[tail.index()] > weight + heuristic[head.index()];
    for (index, (&[first, second], &weight)) in network.edges().iter().zip(instance.weights()).enumerate() {
        if weight == i64::MAX {
            continue;
        }
        let edge = EdgeId::new(index as u32);
        if breaks_consistency(first, second, weight) {
            return Err(AStarError::InconsistentHeuristic {
                edge,
                tail: first,
                head: second,
            });
        }
        if !network.is_directed() && breaks_consistency(second, first, weight) {
            return Err(AStarError::InconsistentHeuristic {
                edge,
                tail: second,
                head: first,
            });
        }
    }
    Ok(())
}

/// The reason an A* query was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AStarError {
    /// A weight is below zero.
    NegativeWeight(NegativeWeight),
    /// The graph has no node `target`, only `nodes` nodes.
    UnknownTarget { target: NodeId, nodes: u32 },
    /// The heuristic does not have one value per node.
    HeuristicCount { nodes: u32, values: usize },
    /// The heuristic value of this node is below zero or above 2⁶² − 1, as the
    /// [module documentation](self#the-heuristic) says.
    HeuristicOutOfRange { node: NodeId },
    /// The heuristic is not consistent on the arc of `edge` from `tail` to `head`: the
    /// tail's value is above the edge's weight plus the head's value. This is the first
    /// such arc, by edge id and then, for an undirected edge, from its first end.
    InconsistentHeuristic { edge: EdgeId, tail: NodeId, head: NodeId },
}

impl From<NegativeWeight> for AStarError {
    fn from(error: NegativeWeight) -> Self {
        Self::NegativeWeight(error)
    }
}

impl Display for AStarError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeWeight(error) => error.fmt(formatter),
            Self::UnknownTarget { target, nodes } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes and no target {}",
                    target.index()
                )
            }
            Self::HeuristicCount { nodes, values } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes but the heuristic {values} values"
                )
            }
            Self::HeuristicOutOfRange { node } => {
                write!(
                    formatter,
                    "the heuristic value of node {} is out of range",
                    node.index()
                )
            }
            Self::InconsistentHeuristic { edge, tail, head } => write!(
                formatter,
                "the heuristic is not consistent on edge {} from node {} to node {}",
                edge.index(),
                tail.index(),
                head.index()
            ),
        }
    }
}

impl Error for AStarError {}
