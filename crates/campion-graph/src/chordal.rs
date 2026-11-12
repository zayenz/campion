//! Recognising chordal graphs, and the clique, colouring and independent set that are
//! easy on them.
//!
//! A graph is chordal when every cycle of four or more nodes has a chord, an edge that
//! joins two nodes of the cycle that are not next to each other. Equivalently, it has a
//! perfect elimination order: an order of its nodes in which the neighbours of each node
//! that come after it are joined to each other, a clique.
//!
//! [`recognise`] returns a [`PerfectEliminationOrder`] for a chordal graph, or a
//! [`ChordlessCycle`] that proves the graph is not chordal. The order then gives a maximum
//! clique, an optimal colouring and a maximum independent set in linear time:
//!
//! ```
//! use campion_graph::chordal::{Instance, recognise};
//! use campion_graph::{Graph, NodeId};
//!
//! // Two triangles that share the edge between nodes 1 and 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 1, 2], &[1, 2, 0, 3, 3])?;
//!
//! let order = recognise(&graph).unwrap();
//! assert_eq!(Instance::new(&graph).check_elimination_order(order.order()), Ok(()));
//! assert_eq!(order.maximum_clique().len(), 3);
//! assert_eq!(order.colouring().colour_count, 3);
//! assert_eq!(order.maximum_independent_set(), [NodeId::new(0), NodeId::new(3)]);
//!
//! // A four-cycle has no chord.
//! let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
//! let cycle = recognise(&square).unwrap_err();
//! assert_eq!(Instance::new(&square).check_chordless_cycle(&cycle.nodes), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Neighbours
//!
//! Recognition sees the simple graph underneath, as [`SimpleGraph`] gives it. A self-loop
//! is inert and parallel edges join two nodes once, so neither changes whether a graph is
//! chordal. Every result depends only on which pairs of nodes are joined, so permuting the
//! input edges changes no result.
//!
//! # The algorithm
//!
//! Tarjan and Yannakakis's maximum cardinality search visits next the unvisited node with
//! the most visited neighbours, and the reverse of its visits is a perfect elimination
//! order exactly when the graph is chordal. A [`BucketQueue`] holds the unvisited nodes at
//! their count of visited neighbours, and hands out the node that reached its count last,
//! so the search starts at node 0. Their zero fill-in test then checks the order. Both run
//! in O(n + m) time for n nodes and m edges.
//!
//! When the test fails, take the node `v` latest in the order whose later neighbours are
//! not a clique. The nodes after it then induce a chordal graph, so every chordless cycle
//! among `v` and the nodes after it passes through `v`. Such a cycle leaves `v` along two
//! later neighbours that are not joined, and returns through nodes after `v` that are not
//! its neighbours. The witness takes a group of those nodes, connected among themselves,
//! whose neighbours next to `v` are not a clique, and joins two of them by a shortest path
//! through the group, which has no chord. Finding the witness takes O(m log n) time.
//!
//! On a chordal graph, each node and its later neighbours form a clique, and the largest
//! of these is a maximum clique. Colouring greedily in the reverse of the order gives each
//! node a colour none of its later neighbours has, so it uses as many colours as the
//! largest clique has nodes, which is optimal. Gavril's algorithm takes each node in the
//! order that no earlier choice is joined to, which gives a maximum independent set: the
//! clique of each chosen node and its later neighbours holds no other choice, and these
//! cliques cover the graph, so no independent set is larger.
//!
//! - R. E. Tarjan and M. Yannakakis, Simple linear-time algorithms to test chordality of
//!   graphs, test acyclicity of hypergraphs, and selectively reduce acyclic hypergraphs,
//!   SIAM Journal on Computing 13(3), 1984, and the addendum in 14(1), 1985.
//! - F. Gavril, Algorithms for minimum coloring, maximum clique, minimum covering by
//!   cliques, and maximum independent set of a chordal graph, SIAM Journal on Computing
//!   1(2), 1972.
//!
//! # Checking
//!
//! [`Instance::check_elimination_order`] confirms that an order is a perfect elimination
//! order, [`Instance::check_chordless_cycle`] that a cycle has no chord, and
//! [`Instance::check_independent_set`] that no edge joins two nodes of a set. They read the
//! graph alone and share nothing with the algorithm. [`colouring::Instance`] checks the
//! clique and the colouring.

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::colouring::{self, Colouring};
use crate::{BucketQueue, Graph, NodeId, SimpleGraph};

mod check;

pub use check::{Instance, Violation};

/// A perfect elimination order of a chordal [`Graph`], from [`recognise`], which gives a
/// maximum clique, an optimal colouring and a maximum independent set.
#[derive(Debug, Clone)]
pub struct PerfectEliminationOrder {
    simple: SimpleGraph,
    order: Vec<NodeId>,
    /// Each node's place in `order`, indexed by [`NodeId`].
    positions: Vec<u32>,
}

impl PerfectEliminationOrder {
    /// Returns every node once, each with its neighbours after it joined to each other.
    pub fn order(&self) -> &[NodeId] {
        &self.order
    }

    /// Returns a largest clique, in ascending order: a node with the most neighbours after
    /// it, the first in the order of those, and those neighbours. A graph with no nodes
    /// gives an empty clique.
    pub fn maximum_clique(&self) -> Vec<NodeId> {
        let rank = |node: NodeId| {
            (
                self.later_neighbours(node).count(),
                Reverse(self.positions[node.index()]),
            )
        };
        let Some(&first) = self.order.iter().max_by_key(|&&node| rank(node)) else {
            return Vec::new();
        };
        let mut clique: Vec<NodeId> = self.later_neighbours(first).collect();
        clique.push(first);
        clique.sort_unstable();
        clique
    }

    /// Colours the graph greedily in the reverse of the order, with as many colours as a
    /// largest clique has nodes, which is optimal.
    pub fn colouring(&self) -> Colouring {
        let reversed: Vec<NodeId> = self.order.iter().rev().copied().collect();
        colouring::colour_in_order(&self.simple, &reversed)
    }

    /// Returns a largest independent set, in ascending order, by Gavril's algorithm: each
    /// node in the order that no node chosen before it is joined to.
    pub fn maximum_independent_set(&self) -> Vec<NodeId> {
        let mut chosen = vec![false; self.order.len()];
        let mut excluded = vec![false; self.order.len()];
        for &node in &self.order {
            if !excluded[node.index()] {
                chosen[node.index()] = true;
                for &neighbour in self.simple.neighbours(node) {
                    excluded[neighbour.index()] = true;
                }
            }
        }
        (0..self.simple.node_count())
            .map(NodeId::new)
            .filter(|node| chosen[node.index()])
            .collect()
    }

    fn later_neighbours(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        later_neighbours(&self.simple, &self.positions, node)
    }
}

/// A cycle of four or more nodes with no chord, which proves a graph is not chordal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordlessCycle {
    /// The cycle's distinct nodes in walking order. Each is joined to the next and the
    /// last to the first, and no other two are joined.
    pub nodes: Vec<NodeId>,
}

impl Display for ChordlessCycle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the graph has a chordless cycle of {} nodes",
            self.nodes.len()
        )
    }
}

impl Error for ChordlessCycle {}

/// Decides whether `graph` is chordal. Returns a perfect elimination order if it is, or
/// a chordless cycle that proves it is not.
pub fn recognise(graph: &Graph) -> Result<PerfectEliminationOrder, ChordlessCycle> {
    let simple = SimpleGraph::new(graph);
    let order = maximum_cardinality_search(&simple);
    let mut positions = vec![0; order.len()];
    for (position, node) in order.iter().enumerate() {
        positions[node.index()] = position as u32;
    }
    match last_non_simplicial(&simple, &order, &positions) {
        None => Ok(PerfectEliminationOrder {
            simple,
            order,
            positions,
        }),
        Some(node) => Err(chordless_cycle_through(&simple, &positions, node)),
    }
}

/// Visits every node, each time the unvisited node with the most visited neighbours, and
/// returns the nodes in the reverse of their visits.
fn maximum_cardinality_search(simple: &SimpleGraph) -> Vec<NodeId> {
    let nodes = simple.node_count();
    let max_degree = (0..nodes)
        .map(|node| simple.degree(NodeId::new(node)))
        .max()
        .unwrap_or(0);
    let mut unvisited = BucketQueue::new(nodes, max_degree);
    // The queue hands out the last arrival first, so push from the highest id.
    for node in (0..nodes).rev() {
        unvisited.push(node, 0);
    }
    let mut visits = Vec::with_capacity(nodes as usize);
    while let Some((item, _)) = unvisited.pop_max() {
        let node = NodeId::new(item);
        visits.push(node);
        for &neighbour in simple.neighbours(node) {
            let item = neighbour.index() as u32;
            if let Some(count) = unvisited.priority(item) {
                unvisited.set_priority(item, count + 1);
            }
        }
    }
    visits.reverse();
    visits
}

/// Returns the node latest in `order` whose later neighbours are not a clique, or `None`
/// if `order` is a perfect elimination order, by Tarjan and Yannakakis's zero fill-in
/// test.
///
/// A node's follower is its first later neighbour. Its later neighbours are a clique
/// when each of them other than the follower is joined to the follower, so the test
/// visits each node `w` in order and confirms, for every earlier neighbour of `w`, that
/// the neighbour's follower is `w` or joined to `w`.
fn last_non_simplicial(simple: &SimpleGraph, order: &[NodeId], positions: &[u32]) -> Option<NodeId> {
    let mut followers: Vec<Option<NodeId>> = vec![None; order.len()];
    // Per node, the latest position of a `w` that is the node or joined to it.
    let mut marks = vec![0_u32; order.len()];
    let mut latest: Option<NodeId> = None;
    for (position, &node) in order.iter().enumerate() {
        let position = position as u32;
        let earlier = || {
            let neighbours = simple.neighbours(node).iter().copied();
            neighbours.filter(move |neighbour| positions[neighbour.index()] < position)
        };
        marks[node.index()] = position;
        for neighbour in earlier() {
            marks[neighbour.index()] = position;
            followers[neighbour.index()].get_or_insert(node);
        }
        for neighbour in earlier() {
            let follower = followers[neighbour.index()].expect("an earlier neighbour has a follower");
            let is_later = latest.is_none_or(|latest| positions[latest.index()] < positions[neighbour.index()]);
            if marks[follower.index()] < position && is_later {
                latest = Some(neighbour);
            }
        }
    }
    latest
}

/// Finds a chordless cycle through `node`, the node latest in the order whose later
/// neighbours are not a clique, as [the module](self#the-algorithm) describes.
fn chordless_cycle_through(simple: &SimpleGraph, positions: &[u32], node: NodeId) -> ChordlessCycle {
    let after = |other: NodeId| positions[other.index()] > positions[node.index()];
    let mut is_neighbour = vec![false; positions.len()];
    for &neighbour in simple.neighbours(node) {
        is_neighbour[neighbour.index()] = true;
    }
    // The nodes after `node` that are not its neighbours, in groups connected among
    // themselves, each with the later neighbours of `node` joined to it.
    let mut groups = Groups::new(positions.len());
    for neighbour in later_neighbours(simple, positions, node) {
        for &start in simple.neighbours(neighbour) {
            if !after(start) || is_neighbour[start.index()] || groups.contains(start) {
                continue;
            }
            let group = groups.collect(simple, start, |other| after(other) && !is_neighbour[other.index()]);
            let mut attached: Vec<NodeId> = group
                .iter()
                .flat_map(|&member| simple.neighbours(member))
                .copied()
                .filter(|&other| after(other) && is_neighbour[other.index()])
                .collect();
            attached.sort_unstable();
            attached.dedup();
            if let Some([first, second]) = unjoined_pair(simple, positions, &attached) {
                let mut nodes = vec![node];
                nodes.extend(groups.shortest_path(simple, first, second));
                return ChordlessCycle { nodes };
            }
        }
    }
    panic!("a node whose later neighbours are not a clique lies on a chordless cycle")
}

/// Returns two nodes of `attached` that are not joined, or `None` if they are a clique.
/// The nodes all come after a node whose later neighbours are not a clique, and so do
/// their later neighbours, which are therefore cliques. So if the first of `attached` in
/// the order is joined to the rest, they are a clique.
fn unjoined_pair(simple: &SimpleGraph, positions: &[u32], attached: &[NodeId]) -> Option<[NodeId; 2]> {
    let &first = attached.iter().min_by_key(|node| positions[node.index()])?;
    let joined = simple.neighbours(first);
    let other = attached
        .iter()
        .copied()
        .find(|&other| other != first && joined.binary_search(&other).is_err())?;
    Some([first, other])
}

/// Disjoint groups of nodes, each connected among the nodes that a filter accepts, found
/// by breadth-first search.
struct Groups {
    /// The group of each node so far, by its number, or `None` if no group holds it.
    labels: Vec<Option<u32>>,
    count: u32,
}

impl Groups {
    fn new(nodes: usize) -> Self {
        Self {
            labels: vec![None; nodes],
            count: 0,
        }
    }

    fn contains(&self, node: NodeId) -> bool {
        self.labels[node.index()].is_some()
    }

    /// Labels a new group with the nodes that `belongs` accepts and `start` reaches
    /// through them, and returns them.
    fn collect(&mut self, simple: &SimpleGraph, start: NodeId, belongs: impl Fn(NodeId) -> bool) -> Vec<NodeId> {
        let label = self.count;
        self.count += 1;
        self.labels[start.index()] = Some(label);
        let mut members = vec![start];
        let mut next = 0;
        while let Some(&member) = members.get(next) {
            next += 1;
            for &neighbour in simple.neighbours(member) {
                if belongs(neighbour) && self.labels[neighbour.index()].is_none() {
                    self.labels[neighbour.index()] = Some(label);
                    members.push(neighbour);
                }
            }
        }
        members
    }

    /// Returns a shortest path from `first` to `second` whose inner nodes are all in the
    /// last group collected, which both are joined to and neither belongs to.
    fn shortest_path(&self, simple: &SimpleGraph, first: NodeId, second: NodeId) -> Vec<NodeId> {
        let label = Some(self.count - 1);
        let mut parents: Vec<Option<NodeId>> = vec![None; self.labels.len()];
        let mut queue = vec![first];
        let mut next = 0;
        while let Some(&current) = queue.get(next) {
            next += 1;
            for &neighbour in simple.neighbours(current) {
                if neighbour == second && current != first {
                    let mut path = vec![second, current];
                    while let Some(parent) = path.last().and_then(|last| parents[last.index()]) {
                        path.push(parent);
                    }
                    path.reverse();
                    return path;
                }
                if self.labels[neighbour.index()] == label && parents[neighbour.index()].is_none() {
                    parents[neighbour.index()] = Some(current);
                    queue.push(neighbour);
                }
            }
        }
        panic!("the group joins both ends")
    }
}

/// Returns the neighbours of `node` after it in the order that `positions` gives.
fn later_neighbours<'a>(
    simple: &'a SimpleGraph,
    positions: &'a [u32],
    node: NodeId,
) -> impl Iterator<Item = NodeId> + 'a {
    let position = positions[node.index()];
    simple
        .neighbours(node)
        .iter()
        .copied()
        .filter(move |neighbour| positions[neighbour.index()] > position)
}
