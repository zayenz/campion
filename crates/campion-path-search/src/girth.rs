//! The girth of a graph or digraph: the number of edges in a shortest cycle.
//!
//! [`shortest_cycle`] finds a shortest cycle of a [`Graph`], and
//! [`shortest_directed_cycle`] one of a [`Digraph`], or `None` if there is none. The
//! girth is the number of edges of that cycle, which is its witness:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, Graph, NodeId};
//! use campion_path_search::girth::{shortest_cycle, shortest_directed_cycle};
//!
//! // A square 0 - 1 - 2 - 3 with a chord from 0 to 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 3, 0], &[1, 2, 3, 0, 2])?;
//! assert_eq!(shortest_cycle(&graph).map(|cycle| cycle.edges.len()), Some(3));
//!
//! // A triangle 0 → 1 → 2 → 0 and an arc 1 → 0, which closes a cycle with 0 → 1.
//! let digraph = Digraph::from_edges(3, &[0, 1, 2, 1], &[1, 2, 0, 0])?;
//! let cycle = shortest_directed_cycle(&digraph).expect("the digraph has a cycle");
//! assert_eq!(cycle.start, NodeId::new(0));
//! assert_eq!(cycle.edges, [EdgeId::new(0), EdgeId::new(3)]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Cycles
//!
//! A cycle here is a closed walk that repeats no edge and no node but its start. Edges
//! are told apart by their ids, so multigraphs are handled as such:
//!
//! - A self-loop is a cycle of one edge, in either kind of graph.
//! - In a [`Graph`], two parallel edges make a cycle of two. One edge there and back
//!   reuses that edge, so it is not a cycle, and on a simple graph every cycle has at
//!   least three edges. The [`Cycle`] that [`dag_paths`](crate::dag_paths) returns to
//!   refuse an undirected edge differs in this.
//! - In a [`Digraph`], two arcs in opposite directions between two nodes make a cycle of
//!   two, and parallel arcs in the same direction make none.
//!
//! So a forest and a DAG have no cycle.
//!
//! # The algorithm
//!
//! A breadth-first search from every node, which takes O(nm) time for n nodes and m
//! edges, and O(n) space besides the graph.
//!
//! In a digraph, the shortest cycle through the start s is a shortest path from s to a
//! node with an arc back to s, followed by that arc.
//!
//! In a graph, each edge (u, v) that the search from s meets outside its tree closes a
//! cycle through the tree paths from u and v up to where they meet, of at most
//! d(u) + d(v) + 1 edges. Let s lie on a shortest cycle C of g edges. Any shortcut would
//! close a shorter cycle, so the search gives each node of C its distance along C. If g
//! is odd, the edge of C opposite s joins two nodes at depth (g − 1) / 2, so it is outside
//! the tree and closes a cycle of g edges. If g is even, the node opposite s is at depth
//! g / 2 and has two edges of C to depth g / 2 − 1, of which only one can be its tree
//! edge, and the other closes a cycle of g edges. So the shortest cycle closed this way
//! over every start is a shortest cycle of the graph.
//!
//! - A. Itai and M. Rodeh, Finding a minimum circuit in a graph, SIAM Journal on
//!   Computing 7(4), 1978.

use campion_graph::{Digraph, EdgeId, Graph, NodeId};

use crate::single_source::{Cycle, Network};

/// Finds a shortest cycle of `graph` that repeats no edge, as [the module](self#cycles)
/// defines it, or `None` if the graph has none. The number of its edges is the girth.
pub fn shortest_cycle(graph: &Graph) -> Option<Cycle> {
    let mut tree = SearchTree::new(graph.node_count());
    let mut shortest: Option<Cycle> = None;
    for start in (0..graph.node_count()).map(NodeId::new) {
        tree.grow(Network::Undirected(graph), start);
        for &node in &tree.order {
            for &arc in graph.arcs(node) {
                let (edge, head) = (arc.edge(), graph.head(arc));
                if tree.is_tree_edge(edge, node, head) {
                    continue;
                }
                let bound = tree.depth(node) + tree.depth(head) + 1;
                if is_shorter(bound, shortest.as_ref()) {
                    shortest = Some(tree.close_cycle(node, edge, head));
                }
            }
        }
    }
    shortest
}

/// Finds a shortest cycle of `graph`, as [the module](self#cycles) defines it, or `None`
/// if the digraph has none. The number of its edges is the girth.
pub fn shortest_directed_cycle(graph: &Digraph) -> Option<Cycle> {
    let mut tree = SearchTree::new(graph.node_count());
    let mut shortest: Option<Cycle> = None;
    for start in (0..graph.node_count()).map(NodeId::new) {
        tree.grow(Network::Directed(graph), start);
        // Each backward arc of an edge entering `start` leads to that edge's source.
        for &arc in graph.in_arcs(start) {
            let source = graph.head(arc);
            if tree.depths[source.index()].is_none() {
                continue;
            }
            if is_shorter(tree.depth(source) + 1, shortest.as_ref()) {
                shortest = Some(tree.close_cycle(source, arc.edge(), start));
            }
        }
    }
    shortest
}

/// Returns whether a cycle of `length` edges would be shorter than `shortest`.
fn is_shorter(length: usize, shortest: Option<&Cycle>) -> bool {
    shortest.is_none_or(|cycle| length < cycle.edges.len())
}

/// A breadth-first search tree of the nodes that one start reaches, kept between starts
/// so that its buffers are reused. [`grow`](Self::grow) resets what the last search set.
struct SearchTree {
    /// Each node's depth, its distance from the start, or `None` if the start does not
    /// reach it.
    depths: Vec<Option<u32>>,
    /// Each reached node's tree edge, by which the search entered it. The start has none.
    parents: Vec<Option<Parent>>,
    /// The reached nodes in the order the search entered them, the start first.
    order: Vec<NodeId>,
}

/// The edge by which the search entered a node, and the node it came from.
#[derive(Debug, Clone, Copy)]
struct Parent {
    edge: EdgeId,
    node: NodeId,
}

impl SearchTree {
    fn new(nodes: u32) -> Self {
        Self {
            depths: vec![None; nodes as usize],
            parents: vec![None; nodes as usize],
            order: Vec::with_capacity(nodes as usize),
        }
    }

    /// Replaces the tree with that of a breadth-first search of `network` from `start`.
    fn grow(&mut self, network: Network<'_>, start: NodeId) {
        for node in self.order.drain(..) {
            self.depths[node.index()] = None;
            self.parents[node.index()] = None;
        }
        self.depths[start.index()] = Some(0);
        self.order.push(start);
        let mut next = 0;
        while let Some(&node) = self.order.get(next) {
            next += 1;
            let depth = self.depths[node.index()].expect("a node is entered with its depth") + 1;
            for &arc in network.search_arcs(node) {
                let head = network.head(arc);
                if self.depths[head.index()].is_none() {
                    self.depths[head.index()] = Some(depth);
                    self.parents[head.index()] = Some(Parent { edge: arc.edge(), node });
                    self.order.push(head);
                }
            }
        }
    }

    /// Returns the depth of a node that the search reached.
    fn depth(&self, node: NodeId) -> usize {
        self.depths[node.index()].expect("the search reached the node") as usize
    }

    /// Returns whether `edge`, between `node` and `head`, is the tree edge of either.
    fn is_tree_edge(&self, edge: EdgeId, node: NodeId, head: NodeId) -> bool {
        let enters = |node: NodeId| self.parents[node.index()].is_some_and(|parent| parent.edge == edge);
        enters(node) || enters(head)
    }

    /// Returns the cycle that `edge`, from `from` to `to`, closes with the tree paths from
    /// both up to where they meet, starting there. Both must be reached, and `edge` must
    /// not be a tree edge.
    fn close_cycle(&self, from: NodeId, edge: EdgeId, to: NodeId) -> Cycle {
        let (mut from_side, mut to_side) = (Vec::new(), Vec::new());
        let (mut upper_from, mut upper_to) = (from, to);
        while upper_from != upper_to {
            // The deeper end climbs, or the end of `from` when both are as deep.
            let (upper, side) = if self.depth(upper_from) >= self.depth(upper_to) {
                (&mut upper_from, &mut from_side)
            } else {
                (&mut upper_to, &mut to_side)
            };
            let parent = self.parents[upper.index()].expect("only the start has no tree edge");
            side.push(parent.edge);
            *upper = parent.node;
        }
        from_side.reverse();
        from_side.push(edge);
        from_side.append(&mut to_side);
        Cycle {
            start: upper_from,
            edges: from_side,
        }
    }
}
