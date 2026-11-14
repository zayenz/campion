//! A shortest path between two nodes by bidirectional Dijkstra, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) with `i64`
//! weights that are not negative.
//!
//! A [`BidirectionalWorkspace`] answers a query for an [`Instance`] of
//! [`single_source`](crate::single_source), which holds the graph, the weights and the
//! source, and a target. The answer is the distance that Dijkstra's algorithm gives and a
//! shortest path of edge ids, which
//! [`check_query`](crate::contraction_hierarchy::check_query) confirms:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::bidirectional::BidirectionalWorkspace;
//! use campion_path_search::contraction_hierarchy::check_query;
//! use campion_path_search::single_source::Instance;
//!
//! // The direct arc 0 → 2 is heavier than the way through node 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::directed(&graph, &[10, 1, 1], NodeId::new(0))?;
//!
//! let mut workspace = BidirectionalWorkspace::new();
//! workspace.query(&instance, NodeId::new(2))?;
//! assert_eq!(workspace.distance(), Some(2));
//! assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);
//! assert_eq!(check_query(&instance, NodeId::new(2), workspace.distance(), workspace.path()), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An infinite weight makes its edge absent, and a target the source cannot reach has no
//! distance and an empty path. A query from a node to itself has distance zero.
//!
//! # The algorithm
//!
//! One Dijkstra search runs forward from the source and another backward from the target,
//! along arcs into each node, each with a [`FourAryHeap`] and lazy deletion. Each step
//! settles a node of the side whose least distance is smaller, the forward side on ties.
//! Whenever a node's distance on one side improves and the other side has reached it, the
//! sum of its two distances is a candidate, and the least candidate so far is the best.
//! The search stops once the two least distances add up to no less than the best, or one
//! side runs out of nodes, and the best is then the distance. Every path from the source
//! to the target either passes a node that both sides have labelled, whose sum is a
//! candidate, or leaves the nodes one side has settled and so is no shorter than the two
//! least distances together. It takes O((n + m) log m) time in the worst case.
//!
//! The path joins the forward search's path from the source to the best node and the
//! backward search's path from there to the target, so its weight is the distance. The two
//! halves share no node but the best one, even with zero weights, so the path is simple. A
//! node on both halves would have both its labels set before the best node's last label,
//! and its sum, the distance too, would then have become the best, which only a strictly
//! smaller sum replaces.
//!
//! Queries are deterministic: the step order is fixed, heaps break ties by node id, and the
//! best node changes only for a strictly better sum. Among tied shortest paths the one
//! returned can differ from Dijkstra's, but the distance is the same.
//!
//! # Why `i64` only and the range
//!
//! A query adds the distances of its two searches, so it groups the additions of a path
//! differently from Dijkstra, which adds in path order, as in a
//! [contraction hierarchy](crate::contraction_hierarchy#why-i64-only). On `f64` rounding
//! could make a distance differ from Dijkstra's. On `i64` every sum is exact. Each side
//! drops any tentative distance above L, the bound of the
//! [range rule](crate::single_source#range), which no shortest distance exceeds, so two
//! distances sum to at most 2L, which that rule keeps finite.
//!
//! - I. Pohl, Bi-directional search, Machine Intelligence 6, 1971.
//! - A. V. Goldberg and C. Harrelson, Computing the shortest path: A* search meets graph
//!   theory, SODA 2005, which states the stopping rule used here.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{ArcId, EdgeId, FourAryHeap, NodeId};

use crate::dijkstra::NegativeWeight;
use crate::labels::Labels;
use crate::single_source::{Instance, Network};

/// The buffers of a bidirectional query and its last answer, reused between queries.
///
/// Once it has answered a query, a query on a graph with no more nodes and no more arcs to
/// search allocates nothing. A directed edge gives one arc to search and an undirected edge
/// two. An answer replaces the one before it, and a refused query leaves it in place.
#[derive(Debug, Clone, Default)]
pub struct BidirectionalWorkspace {
    /// The search from the source, along the arcs out of each node.
    forward: SearchSide,
    /// The search from the target, along the arcs into each node.
    backward: SearchSide,
    distance: Option<i64>,
    path: Vec<EdgeId>,
}

impl BidirectionalWorkspace {
    /// Creates a workspace with no buffers yet and no answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a shortest path from the instance's source to `target` and replaces the
    /// previous answer with it. It checks, in this order, that no weight is negative and
    /// that `target` is a node.
    pub fn query(&mut self, instance: &Instance<'_, i64>, target: NodeId) -> Result<(), BidirectionalError> {
        if let Some(edge) = instance.first_negative_edge() {
            return Err(NegativeWeight { edge }.into());
        }
        let nodes = instance.network().node_count();
        if target.index() >= nodes as usize {
            return Err(BidirectionalError::UnknownTarget { target, nodes });
        }
        self.prepare(instance.network());
        let meeting = self.search(instance, target);
        self.distance = meeting.map(|meeting| meeting.distance);
        if let Some(meeting) = meeting {
            self.join_halves(instance.network(), meeting.node);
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

    /// Clears the previous answer and makes room for a query on `network`, so that the
    /// query itself allocates nothing.
    fn prepare(&mut self, network: Network<'_>) {
        let nodes = network.node_count() as usize;
        // A push follows a strict improvement through an arc, and each side relaxes each
        // arc once, so the start and one push per arc fill a side's heap at most.
        let pushes = network.arc_count() + 1;
        self.forward.prepare(nodes, pushes);
        self.backward.prepare(nodes, pushes);
        self.distance = None;
        self.path.clear();
        self.path.reserve(nodes);
    }

    /// Runs both searches and returns where they meet on a shortest path, or `None` if the
    /// target is unreachable.
    fn search(&mut self, instance: &Instance<'_, i64>, target: NodeId) -> Option<Meeting> {
        let network = instance.network();
        let source = instance.source();
        self.forward.start(source);
        self.backward.start(target);
        let mut best = (source == target).then_some(Meeting {
            node: source,
            distance: 0,
        });
        loop {
            let (Some(forward_least), Some(backward_least)) = (self.forward.least(), self.backward.least()) else {
                return best;
            };
            if best.is_some_and(|best| forward_least + backward_least >= best.distance) {
                return best;
            }
            if forward_least <= backward_least {
                self.forward
                    .step(&self.backward, instance, |node| network.search_arcs(node), &mut best);
            } else {
                self.backward.step(
                    &self.forward,
                    instance,
                    |node| network.reverse_search_arcs(node),
                    &mut best,
                );
            }
        }
    }

    /// Joins the forward path from the source to `meeting` with the backward path from
    /// there to the target.
    fn join_halves(&mut self, network: Network<'_>, meeting: NodeId) {
        self.forward.labels.trace_forward(network, meeting, &mut self.path);
        let mut node = meeting;
        while let Some(edge) = self.backward.labels.parent(node) {
            self.path.push(edge);
            node = network
                .head_leaving(edge, node)
                .expect("a backward parent edge leaves the node it reached");
        }
    }
}

/// The node where the two searches meet on a shortest path, and its distance.
#[derive(Debug, Clone, Copy)]
struct Meeting {
    node: NodeId,
    distance: i64,
}

/// One of the two searches of a query.
#[derive(Debug, Clone, Default)]
struct SearchSide {
    labels: Labels,
    /// Nodes with the distance they had when pushed.
    heap: FourAryHeap<(i64, NodeId)>,
}

impl SearchSide {
    /// Clears the last query's labels and heap, and makes room for `nodes` nodes and
    /// `pushes` pushes.
    fn prepare(&mut self, nodes: usize, pushes: usize) {
        self.labels.reset(nodes);
        self.heap.clear();
        self.heap.reserve(pushes);
    }

    fn start(&mut self, node: NodeId) {
        self.labels.improve(node, 0, None);
        self.heap.push((0, node));
    }

    /// Returns the least distance in the heap, a lower bound on the distance of every node
    /// this side has not settled, or `None` if the heap is empty.
    fn least(&self) -> Option<i64> {
        self.heap.peek().map(|&(distance, _)| distance)
    }

    /// Settles the next node of this side, through the arcs that `arcs` gives, unless its
    /// copy in the heap is stale. Where it improves a node that `other` has reached, it
    /// updates `best` if their sum is smaller.
    fn step<'a>(
        &mut self,
        other: &Self,
        instance: &Instance<'a, i64>,
        arcs: impl Fn(NodeId) -> &'a [ArcId],
        best: &mut Option<Meeting>,
    ) {
        let network = instance.network();
        let limit = instance.distance_limit();
        let (distance, node) = self.heap.pop().expect("a step follows a non-empty heap");
        if distance > self.labels.distance(node) {
            return;
        }
        for &arc in arcs(node) {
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
            self.heap.push((candidate, head));
            let other_distance = other.labels.distance(head);
            if other_distance != i64::MAX {
                let sum = candidate + other_distance;
                if best.is_none_or(|best| sum < best.distance) {
                    *best = Some(Meeting {
                        node: head,
                        distance: sum,
                    });
                }
            }
        }
    }
}

/// The reason a bidirectional query was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BidirectionalError {
    /// A weight is below zero.
    NegativeWeight(NegativeWeight),
    /// The graph has no node `target`, only `nodes` nodes.
    UnknownTarget { target: NodeId, nodes: u32 },
}

impl From<NegativeWeight> for BidirectionalError {
    fn from(error: NegativeWeight) -> Self {
        Self::NegativeWeight(error)
    }
}

impl Display for BidirectionalError {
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
        }
    }
}

impl Error for BidirectionalError {}
