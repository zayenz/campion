//! A feedback arc set of a [`Digraph`]: edges whose removal leaves no cycle.
//!
//! [`greedy`] orders the nodes by the greedy rule of Eades, Lin and Smyth and returns the
//! edges that run backwards in that order:
//!
//! ```
//! use campion_graph::feedback_arc_set::greedy;
//! use campion_graph::{Digraph, EdgeId};
//!
//! // A triangle 0 → 1 → 2 → 0, with a self-loop on node 1.
//! let graph = Digraph::from_edges(3, &[0, 1, 2, 1], &[1, 2, 0, 1])?;
//!
//! let feedback = greedy(&graph);
//! assert_eq!(feedback.len(), 2);
//! assert!(feedback.contains(&EdgeId::new(3)));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Self-loops
//!
//! Elsewhere in this crate a self-loop is inert, and [`scc::topological_order`] ignores
//! it. Here a self-loop is a cycle of one edge, so every self-loop is in the set. The
//! other edges of the set are exactly the ones that run backwards, and without them the
//! remaining edges admit a topological order.
//!
//! # Size
//!
//! Finding a smallest feedback arc set is NP-hard, so the set promises no minimality.
//! It holds every self-loop and at most half of the other edges, rounded down, and it is
//! empty on a graph with no cycle other than self-loops.
//!
//! # The algorithm
//!
//! The order grows from both ends. Repeatedly, among the nodes not yet placed, a sink
//! goes to the back, otherwise a source goes to the front, otherwise a node whose
//! outgoing edges most outnumber its incoming ones goes to the front. Degrees count only
//! edges between unplaced nodes, and no self-loop. Each placement turns the node's
//! remaining edges into forward or backward ones, and at most half of them are backward:
//! none for a sink or a source, and for the third kind its incoming edges, which are
//! not more than its outgoing ones because outgoing minus incoming sums to zero over the
//! unplaced nodes. That gives the bound on the size.
//!
//! Nodes wait in buckets by that difference, so the order takes O(n + m) time for n
//! nodes and m edges. Ties go to the node that entered its bucket last.
//!
//! - P. Eades, X. Lin and W. F. Smyth, A fast and effective heuristic for the feedback
//!   arc set problem, Information Processing Letters 47(6), 1993.
//!
//! [`scc::topological_order`]: crate::scc::topological_order

use crate::{Digraph, EdgeId, NodeId};

/// Returns, in ascending order, every self-loop of `graph` and every other edge that runs
/// backwards in the greedy order of Eades, Lin and Smyth, as [the module](self) says.
pub fn greedy(graph: &Digraph) -> Vec<EdgeId> {
    let mut position = vec![0; graph.node_count() as usize];
    for (index, node) in greedy_order(graph).into_iter().enumerate() {
        position[node.index()] = index;
    }
    (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| {
            let [source, target] = graph.ends(edge);
            // A self-loop has equal positions, so it is kept too.
            position[source.index()] >= position[target.index()]
        })
        .collect()
}

/// Returns every node of `graph` once, sinks gathered at the back and the rest at the
/// front, as [the module](self#the-algorithm) says.
fn greedy_order(graph: &Digraph) -> Vec<NodeId> {
    let mut unplaced = Unplaced::new(graph);
    let mut front = Vec::new();
    let mut back = Vec::new();
    while let Some((node, end)) = unplaced.next_placement() {
        match end {
            End::Front => front.push(node),
            End::Back => back.push(node),
        }
        unplaced.place(graph, node);
    }
    front.extend(back.into_iter().rev());
    front
}

/// Which end of the order a node goes to.
#[derive(Debug, Clone, Copy)]
enum End {
    Front,
    Back,
}

const NONE: u32 = u32::MAX;
const SINKS: usize = 0;
const SOURCES: usize = 1;
const FIRST_DIFFERENCE_BUCKET: usize = 2;

/// The nodes not yet placed, each in one bucket: the sinks, the sources, or the nodes
/// with a given difference between outgoing and incoming edges. Each bucket is a doubly
/// linked list through `next` and `previous`.
struct Unplaced {
    /// Edges to other unplaced nodes, indexed by [`NodeId`].
    out_degrees: Vec<u32>,
    /// Edges from other unplaced nodes, indexed by [`NodeId`].
    in_degrees: Vec<u32>,
    is_placed: Vec<bool>,
    /// Each node's bucket, indexed by [`NodeId`].
    buckets: Vec<usize>,
    /// Each bucket's first node, or [`NONE`].
    firsts: Vec<u32>,
    next: Vec<u32>,
    previous: Vec<u32>,
    /// The largest degree at the start, which shifts differences to bucket indices.
    largest_degree: u32,
    /// No difference bucket above this one holds a node.
    highest_difference_bucket: usize,
}

impl Unplaced {
    fn new(graph: &Digraph) -> Self {
        let nodes = graph.node_count() as usize;
        let mut out_degrees = vec![0; nodes];
        let mut in_degrees = vec![0; nodes];
        for &[source, target] in graph.edges() {
            if source != target {
                out_degrees[source.index()] += 1;
                in_degrees[target.index()] += 1;
            }
        }
        let largest_degree = out_degrees.iter().chain(&in_degrees).copied().max().unwrap_or(0);
        let mut unplaced = Self {
            out_degrees,
            in_degrees,
            is_placed: vec![false; nodes],
            buckets: vec![SINKS; nodes],
            firsts: vec![NONE; FIRST_DIFFERENCE_BUCKET + 2 * largest_degree as usize + 1],
            next: vec![NONE; nodes],
            previous: vec![NONE; nodes],
            largest_degree,
            highest_difference_bucket: FIRST_DIFFERENCE_BUCKET,
        };
        for node in (0..graph.node_count()).rev() {
            unplaced.insert(node);
        }
        unplaced
    }

    /// Returns the node to place next and its end, or `None` once every node is placed.
    fn next_placement(&mut self) -> Option<(NodeId, End)> {
        if self.firsts[SINKS] != NONE {
            return Some((NodeId::new(self.firsts[SINKS]), End::Back));
        }
        if self.firsts[SOURCES] != NONE {
            return Some((NodeId::new(self.firsts[SOURCES]), End::Front));
        }
        while self.highest_difference_bucket > FIRST_DIFFERENCE_BUCKET
            && self.firsts[self.highest_difference_bucket] == NONE
        {
            self.highest_difference_bucket -= 1;
        }
        let first = self.firsts[self.highest_difference_bucket];
        (first != NONE).then(|| (NodeId::new(first), End::Front))
    }

    /// Removes `node` and lowers the degrees of its unplaced neighbours.
    fn place(&mut self, graph: &Digraph, node: NodeId) {
        self.unlink(node.index() as u32);
        self.is_placed[node.index()] = true;
        for &target in graph.out_neighbours(node) {
            if !self.is_placed[target.index()] {
                self.in_degrees[target.index()] -= 1;
                self.rebucket(target.index() as u32);
            }
        }
        for &arc in graph.in_arcs(node) {
            let source = graph.head(arc);
            if !self.is_placed[source.index()] {
                self.out_degrees[source.index()] -= 1;
                self.rebucket(source.index() as u32);
            }
        }
    }

    /// Returns the bucket that `node`'s degrees put it in.
    fn bucket_of(&self, node: u32) -> usize {
        let out_degree = self.out_degrees[node as usize];
        let in_degree = self.in_degrees[node as usize];
        if out_degree == 0 {
            SINKS
        } else if in_degree == 0 {
            SOURCES
        } else {
            FIRST_DIFFERENCE_BUCKET + (self.largest_degree + out_degree - in_degree) as usize
        }
    }

    fn rebucket(&mut self, node: u32) {
        if self.bucket_of(node) != self.buckets[node as usize] {
            self.unlink(node);
            self.insert(node);
        }
    }

    /// Puts `node` first in the bucket of its degrees.
    fn insert(&mut self, node: u32) {
        let bucket = self.bucket_of(node);
        let first = self.firsts[bucket];
        self.buckets[node as usize] = bucket;
        self.next[node as usize] = first;
        self.previous[node as usize] = NONE;
        if first != NONE {
            self.previous[first as usize] = node;
        }
        self.firsts[bucket] = node;
        if bucket >= FIRST_DIFFERENCE_BUCKET {
            self.highest_difference_bucket = self.highest_difference_bucket.max(bucket);
        }
    }

    fn unlink(&mut self, node: u32) {
        let next = self.next[node as usize];
        let previous = self.previous[node as usize];
        if previous == NONE {
            self.firsts[self.buckets[node as usize]] = next;
        } else {
            self.next[previous as usize] = next;
        }
        if next != NONE {
            self.previous[next as usize] = previous;
        }
    }
}
