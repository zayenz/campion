//! A shortest path between two nodes by A* search, guided by a consistent heuristic, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) with `i64`
//! weights that are not negative.
//!
//! An [`AStarWorkspace`] answers a query for an [`Instance`] of
//! [`single_source`](crate::single_source), which holds the graph, the weights and the
//! source, a target, and a heuristic value per node. The answer is the distance that
//! Dijkstra's algorithm gives and a shortest path of edge ids. On request the workspace
//! writes [evidence](self#evidence) for it, which
//! [`Instance::check_point_to_point`] confirms:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::astar::AStarWorkspace;
//! use campion_path_search::single_source::{Instance, PointToPointEvidence};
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
//!
//! let mut evidence = PointToPointEvidence::default();
//! workspace.write_evidence(&heuristic, &mut evidence);
//! assert_eq!(
//!     instance.check_point_to_point(NodeId::new(2), workspace.distance(), workspace.path(), &evidence),
//!     Ok(())
//! );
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
//! Repeated queries with the same graph, weights and heuristic need the check only once. A
//! [`GuidedInstance`] holds the instance and the heuristic together, checked when it is made,
//! so the heuristic cannot be paired with other weights. [`AStarWorkspace::query_guided`]
//! then searches without the check, from the source that [`GuidedInstance::with_source`]
//! sets. Consistency does not depend on the target, so a guided query may go to any node,
//! though the search settles fewest nodes toward the one the heuristic estimates.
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
//! # Evidence
//!
//! [`AStarWorkspace::write_evidence`] writes the evidence for the last answer that
//! [`Instance::check_point_to_point`] confirms: a potential for a distance and an
//! unreachable set for `None`. A query does not compute it. The method takes the query's
//! heuristic again, because the workspace keeps none, and writes one value per node in
//! O(n) time.
//!
//! Let l(v) be a node's label when the search stops, infinite for a node it never reached,
//! and call a node expanded if the search took it from the heap and relaxed its arcs. The
//! target leaves the heap but is not expanded.
//!
//! 1. Consistency makes the reduced weights non-negative, so the heap gives out keys in
//!    non-decreasing order and an expanded node u has its exact distance, at most
//!    (n − 1)W. So for each arc u → v of finite weight w, l(u) + w is at most nW ≤ L, the
//!    search does not drop it, and l(v) ≤ l(u) + w holds from then on, since labels only
//!    fall.
//!
//! For a distance D, let K = D + h(t), the key with which the target t left the heap. The
//! potential is
//!
//! p(v) = min(l(v), K − h(v)).
//!
//! This is Dijkstra's potential on the reduced weights, the reduced distance from the
//! source s capped at the target's, shifted back by h(v) − h(s). It passes the check:
//!
//! 2. The target leaves the heap with the least key, K, so l(t) = K − h(t). Every other
//!    reached node that is not expanded still has a heap entry with key l(v) + h(v), so
//!    l(v) ≥ K − h(v). So p(v) = K − h(v) for every node that is not expanded, reached or
//!    not.
//! 3. p(t) = K − h(t) = D. Consistency added along a shortest path gives
//!    h(s) ≤ D + h(t), so K − h(s) ≥ 0 = l(s) and p(s) = 0. Then p(t) − p(s) = D, whatever
//!    h(t) is: the argument nowhere needs h(t) to be zero.
//! 4. Take an arc u → v of finite weight w. Consistency, h(u) ≤ w + h(v), gives
//!    K − h(v) ≤ K − h(u) + w. If u is expanded, then also p(v) ≤ l(v) ≤ l(u) + w by
//!    step 1, so p(v) ≤ min(l(u), K − h(u)) + w = p(u) + w. If it is not, p(u) = K − h(u)
//!    by step 2, and p(v) ≤ K − h(v) ≤ p(u) + w.
//!
//! Each value is at least −h(v) > −2⁶² and at most K < L + 2⁶² < 2⁶³, so it fits in
//! `i64` without saturation.
//!
//! For `None` the set is the nodes the search reached. The heap ran empty, so the search
//! expanded each of them. The set holds s, and not t, which would have left the heap with
//! a distance. By step 1 every arc of finite weight from a node of the set reached its
//! head, so no such arc leaves the set.
//!
//! - P. E. Hart, N. J. Nilsson and B. Raphael, A formal basis for the heuristic
//!   determination of minimum cost paths, IEEE Transactions on Systems Science and
//!   Cybernetics 4(2), 1968.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, FourAryHeap, NodeId};

use crate::dijkstra::NegativeWeight;
use crate::labels::Labels;
use crate::single_source::{Instance, PointToPointEvidence};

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
    /// The last answered query, or `None` before the first.
    answered: Option<AnsweredQuery>,
}

/// What [`AStarWorkspace::write_evidence`] needs of the last answered query besides its
/// labels and distance.
#[derive(Debug, Clone, Copy)]
struct AnsweredQuery {
    target: NodeId,
    nodes: usize,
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
        if let Some(edge) = instance.first_negative_edge() {
            return Err(NegativeWeight { edge }.into());
        }
        confirm_target(instance, target)?;
        let guided = GuidedInstance::new(instance, heuristic)?;
        self.answer(&guided, target);
        Ok(())
    }

    /// Finds a shortest path from the guided instance's source to `target`, as
    /// [`query`](Self::query) does, but without checking the heuristic again, and replaces
    /// the previous answer with it. It refuses only a `target` that is not a node.
    pub fn query_guided(&mut self, instance: &GuidedInstance<'_>, target: NodeId) -> Result<(), AStarError> {
        confirm_target(&instance.instance, target)?;
        self.answer(instance, target);
        Ok(())
    }

    /// Replaces `evidence` with the evidence for the last answer, a potential for a
    /// distance and an unreachable set for `None`, which
    /// [`Instance::check_point_to_point`] confirms, as the
    /// [module documentation](self#evidence) proves. `heuristic` must be the one the query
    /// took. With another, the evidence may fail the check. Once `evidence` has held
    /// evidence of the same kind for as many nodes, this allocates nothing.
    ///
    /// # Panics
    ///
    /// If the workspace has answered no query, or `heuristic` does not have one value per
    /// node of the last query's graph.
    pub fn write_evidence(&self, heuristic: &[i64], evidence: &mut PointToPointEvidence) {
        let answered = self
            .answered
            .expect("the workspace has answered a query before it writes evidence");
        assert_eq!(
            heuristic.len(),
            answered.nodes,
            "the heuristic has one value per node of the last query's graph"
        );
        let nodes = (0..answered.nodes as u32).map(NodeId::new);
        match self.distance {
            Some(distance) => {
                // With the query's heuristic these values fit in i64, as the module
                // documentation shows. Saturation only guards another heuristic.
                let target_key = distance.saturating_add(heuristic[answered.target.index()]);
                let value = |node: NodeId| {
                    let cap = target_key.saturating_sub(heuristic[node.index()]);
                    self.labels.distance(node).min(cap)
                };
                evidence.write_potential(nodes.map(value));
            }
            None => evidence.write_unreachable_set(nodes.map(|node| self.labels.has_reached(node))),
        }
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

    /// Answers the query of a checked instance and target, and records it for
    /// [`write_evidence`](Self::write_evidence).
    fn answer(&mut self, guided: &GuidedInstance<'_>, target: NodeId) {
        let network = guided.instance.network();
        self.labels.reset(network.node_count() as usize);
        // A push follows a strict improvement through an arc, and with a consistent
        // heuristic each arc is relaxed once, so the source and one push per arc fill the
        // heap at most.
        self.heap.clear();
        self.heap.reserve(network.arc_count() + 1);
        self.path.clear();
        self.path.reserve(network.node_count() as usize);

        self.distance = self.search(guided, target);
        if self.distance.is_some() {
            self.labels.trace_forward(network, target, &mut self.path);
        }
        self.answered = Some(AnsweredQuery {
            target,
            nodes: network.node_count() as usize,
        });
    }

    /// Runs the search until the target settles, and returns its distance, or `None` if the
    /// source cannot reach it.
    fn search(&mut self, guided: &GuidedInstance<'_>, target: NodeId) -> Option<i64> {
        let GuidedInstance { instance, heuristic } = *guided;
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

/// Refuses a `target` that is not a node of the instance's graph.
fn confirm_target(instance: &Instance<'_, i64>, target: NodeId) -> Result<(), AStarError> {
    let nodes = instance.network().node_count();
    if target.index() >= nodes as usize {
        return Err(AStarError::UnknownTarget { target, nodes });
    }
    Ok(())
}

/// An [`Instance`] and a heuristic checked to be consistent on its weights, for repeated
/// queries by [`AStarWorkspace::query_guided`] that skip the check, as the
/// [module documentation](self#the-heuristic) explains.
///
/// ```
/// use campion_graph::{Digraph, NodeId};
/// use campion_path_search::astar::{AStarWorkspace, GuidedInstance};
/// use campion_path_search::single_source::Instance;
///
/// // A path 0 → 1 → 2 → 3 and a heavier arc 0 → 3.
/// let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
/// let instance = Instance::directed(&graph, &[1, 1, 1, 5], NodeId::new(0))?;
/// // The number of steps to node 3, checked once.
/// let guided = GuidedInstance::new(&instance, &[3, 2, 1, 0])?;
///
/// let mut workspace = AStarWorkspace::new();
/// for (source, distance) in [(0, 3), (1, 2), (2, 1)] {
///     workspace.query_guided(&guided.with_source(NodeId::new(source)), NodeId::new(3))?;
///     assert_eq!(workspace.distance(), Some(distance));
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy)]
pub struct GuidedInstance<'a> {
    instance: Instance<'a, i64>,
    heuristic: &'a [i64],
}

impl<'a> GuidedInstance<'a> {
    /// Checks, in this order, that no weight is negative, that there is one heuristic value
    /// per node, that each is in range, and that the heuristic is consistent on every arc,
    /// in O(n + m) time, and holds the instance and the heuristic together. It allocates
    /// nothing.
    pub fn new(instance: &Instance<'a, i64>, heuristic: &'a [i64]) -> Result<Self, AStarError> {
        if let Some(edge) = instance.first_negative_edge() {
            return Err(NegativeWeight { edge }.into());
        }
        let network = instance.network();
        let nodes = network.node_count();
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
        Ok(Self {
            instance: *instance,
            heuristic,
        })
    }

    /// Reuses the checked instance and heuristic with a new source in constant time.
    ///
    /// # Panics
    ///
    /// If `source` is outside the graph.
    pub fn with_source(&self, source: NodeId) -> Self {
        Self {
            instance: self.instance.with_source(source),
            ..*self
        }
    }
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
