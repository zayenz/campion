//! Euler trails and circuits: a walk that uses every edge exactly once.
//!
//! An [`Instance`] holds a [`Graph`] or a [`Digraph`], and [`solve`] returns an
//! [`EulerOutcome`]: an Euler circuit, an open Euler trail when no circuit exists, or an
//! [`Obstruction`] that proves that no trail exists. Each one can be checked against the
//! graph alone:
//!
//! ```
//! use campion_graph::euler::{EulerOutcome, Instance, solve};
//! use campion_graph::{Digraph, Graph};
//!
//! // A triangle with a pendant edge from node 0 to node 3: nodes 0 and 3 are odd.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//! let instance = Instance::Undirected(graph);
//! let EulerOutcome::Trail(trail) = solve(&instance) else {
//!     panic!("two odd nodes give an open trail");
//! };
//! assert_eq!(trail.len(), 4);
//! assert_eq!(instance.check_trail(&trail), Ok(()));
//!
//! // Two arcs out of node 0 and none back leave no trail.
//! let instance = Instance::Directed(Digraph::from_edges(3, &[0, 0], &[1, 2])?);
//! let EulerOutcome::Obstruction(obstruction) = solve(&instance) else {
//!     panic!("node 0 has two more arcs out than in");
//! };
//! assert_eq!(instance.check_obstruction(&obstruction), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! A trail is a sequence of [`ArcId`]s: arc `2e` traverses edge `e` from its first end to
//! its second, and arc `2e + 1` back. On a digraph every arc is forward. Parallel edges
//! are traversed separately. Self-loops, which the rest of the crate treats as inert, are
//! traversed here too, because an Euler trail must use every edge: a self-loop adds two to
//! its node's degree in a graph, and one to each of its in- and out-degree in a digraph.
//! A graph without edges has the empty circuit.
//!
//! This solve runs to completion, so it takes no limits. Permuting the edges can change
//! which trail it returns, but never whether a trail exists or whether it is a circuit.
//!
//! # The algorithm
//!
//! Hierholzer's, in O(n + m) time for n nodes and m edges, with an explicit stack in place
//! of recursion so that a long trail cannot overflow the call stack. A trail exists exactly
//! when the edges lie in one weakly connected component and the nodes are balanced: in a
//! graph at most two nodes have odd degree, and in a digraph each node's out-degree minus
//! its in-degree is zero, except that one node may have one more arc out and another one
//! more arc in. A circuit exists when every node is balanced. Otherwise the trail must
//! start at an odd node, or at the node with an arc to spare, and [`solve`] starts it
//! there. It checks the degrees first, then walks from the start, extending the walk with
//! unused edges and splicing in the closed detours it finds on the way back. A walk that
//! leaves an edge unused shows that the edges are not connected.
//!
//! - C. Hierholzer, Über die Möglichkeit, einen Linienzug ohne Wiederholung und ohne
//!   Unterbrechung zu umfahren, Mathematische Annalen 6, 1873.
//!
//! # Checking
//!
//! [`Instance::check_trail`] confirms that a trail takes each edge exactly once, along an
//! arc of the edge, forward only on a digraph, and that each arc starts where the one
//! before it ends. [`Instance::check_circuit`] also confirms that it ends where it starts.
//! [`Instance::check_obstruction`] confirms an [`Obstruction`]:
//!
//! - [`Obstruction::Unbalanced`]: each listed node is unbalanced and together they are out
//!   of balance by more than two. A trail enters and leaves each node it passes through,
//!   so only its two ends can be out of balance, each by one.
//! - [`Obstruction::Disconnected`]: both nodes have an edge, and no chain of edges joins
//!   them, ignoring direction, so no trail can use the edges at both.
//!
//! The checks count degrees from the edge list and join components with a
//! [`UnionFind`](crate::UnionFind), sharing nothing with the search.

use crate::{ArcId, Digraph, EdgeId, Graph, NodeId};

mod check;

pub use check::Violation;

/// The graph or digraph whose edges a trail must use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instance {
    /// Each edge may be traversed either way.
    Undirected(Graph),
    /// Each edge is traversed from its first end to its second only.
    Directed(Digraph),
}

/// What [`solve`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EulerOutcome {
    /// A trail that uses every edge once and ends where it starts.
    Circuit(Vec<ArcId>),
    /// A trail that uses every edge once and ends elsewhere, because no circuit exists. It
    /// starts at an odd node, or at the node with one more arc out than in.
    Trail(Vec<ArcId>),
    /// The proof that no trail exists.
    Obstruction(Obstruction),
}

/// A reason that no Euler trail exists, which [`Instance::check_obstruction`] confirms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Obstruction {
    /// The unbalanced nodes, in ascending order, whose imbalance adds up to more than two:
    /// in a graph the nodes of odd degree, more than two of them, and in a digraph the
    /// nodes whose out-degree and in-degree differ, by more than two in all.
    Unbalanced(Vec<NodeId>),
    /// Two nodes that both have an edge but lie in different weakly connected components.
    Disconnected([NodeId; 2]),
}

/// Returns an Euler circuit of `instance` if one exists, otherwise an Euler trail if one
/// exists, otherwise an obstruction, by the [algorithm](self#the-algorithm) of the module.
pub fn solve(instance: &Instance) -> EulerOutcome {
    let unbalanced = instance.unbalanced_nodes();
    let total_imbalance: u64 = unbalanced.iter().map(|&node| instance.imbalance(node)).sum();
    if total_imbalance > 2 {
        return EulerOutcome::Obstruction(Obstruction::Unbalanced(unbalanced));
    }
    let Some(start) = instance.trail_start(&unbalanced) else {
        return EulerOutcome::Circuit(Vec::new());
    };
    let trail = hierholzer(instance, start);
    if let Some(edge) = first_unused_edge(instance, &trail) {
        let elsewhere = instance.ends(edge)[0];
        return EulerOutcome::Obstruction(Obstruction::Disconnected([start, elsewhere]));
    }
    if unbalanced.is_empty() {
        EulerOutcome::Circuit(trail)
    } else {
        EulerOutcome::Trail(trail)
    }
}

impl Instance {
    pub(crate) fn node_count(&self) -> u32 {
        match self {
            Self::Undirected(graph) => graph.node_count(),
            Self::Directed(graph) => graph.node_count(),
        }
    }

    /// Returns the ends of every edge, indexed by [`EdgeId`].
    pub(crate) fn edges(&self) -> &[[NodeId; 2]] {
        match self {
            Self::Undirected(graph) => graph.edges(),
            Self::Directed(graph) => graph.edges(),
        }
    }

    fn ends(&self, edge: EdgeId) -> [NodeId; 2] {
        self.edges()[edge.index()]
    }

    /// Returns the arcs along which a trail can leave `node`.
    fn arcs_leaving(&self, node: NodeId) -> &[ArcId] {
        match self {
            Self::Undirected(graph) => graph.arcs(node),
            Self::Directed(graph) => graph.out_arcs(node),
        }
    }

    fn head(&self, arc: ArcId) -> NodeId {
        match self {
            Self::Undirected(graph) => graph.head(arc),
            Self::Directed(graph) => graph.head(arc),
        }
    }

    /// Returns how far `node` is from balance: its degree modulo two in a graph, and the
    /// difference between its out-degree and its in-degree in a digraph.
    fn imbalance(&self, node: NodeId) -> u64 {
        match self {
            Self::Undirected(graph) => graph.arcs(node).len() as u64 % 2,
            Self::Directed(graph) => graph.out_arcs(node).len().abs_diff(graph.in_arcs(node).len()) as u64,
        }
    }

    fn unbalanced_nodes(&self) -> Vec<NodeId> {
        (0..self.node_count())
            .map(NodeId::new)
            .filter(|&node| self.imbalance(node) > 0)
            .collect()
    }

    /// Returns where a trail must start, given the nodes out of balance by two at most:
    /// an odd node of a graph, the node of a digraph with an arc to spare, or else the
    /// first end of the first edge. Returns `None` if there are no edges.
    fn trail_start(&self, unbalanced: &[NodeId]) -> Option<NodeId> {
        let forced = match self {
            Self::Undirected(_) => unbalanced.first().copied(),
            Self::Directed(graph) => unbalanced
                .iter()
                .copied()
                .find(|&node| graph.out_arcs(node).len() > graph.in_arcs(node).len()),
        };
        forced.or_else(|| self.edges().first().map(|&[first, _]| first))
    }
}

/// Returns the trail that Hierholzer's algorithm finds from `start` over the edges that
/// `start` can reach. It uses all of them when the nodes are balanced enough for a trail
/// to start at `start`.
fn hierholzer(instance: &Instance, start: NodeId) -> Vec<ArcId> {
    let mut is_used = vec![false; instance.edges().len()];
    // Each node's next arc to try, which only moves past arcs whose edge is used.
    let mut next_arc = vec![0; instance.node_count() as usize];
    // The walk so far, each node with the arc that entered it. A node whose arcs are used
    // up is popped, and its arc goes onto the trail, which so builds up from its end.
    let mut walk: Vec<(NodeId, Option<ArcId>)> = vec![(start, None)];
    let mut trail = Vec::with_capacity(is_used.len());
    while let Some(&(node, entry)) = walk.last() {
        let arcs = instance.arcs_leaving(node);
        let cursor = &mut next_arc[node.index()];
        while *cursor < arcs.len() && is_used[arcs[*cursor].edge().index()] {
            *cursor += 1;
        }
        if let Some(&arc) = arcs.get(*cursor) {
            is_used[arc.edge().index()] = true;
            walk.push((instance.head(arc), Some(arc)));
        } else {
            walk.pop();
            trail.extend(entry);
        }
    }
    trail.reverse();
    trail
}

/// Returns the first edge that `trail` does not use, if any.
fn first_unused_edge(instance: &Instance, trail: &[ArcId]) -> Option<EdgeId> {
    let edge_count = instance.edges().len();
    if trail.len() == edge_count {
        return None;
    }
    let mut is_used = vec![false; edge_count];
    for arc in trail {
        is_used[arc.edge().index()] = true;
    }
    let edge = is_used.iter().position(|&used| !used)?;
    Some(EdgeId::new(edge as u32))
}
