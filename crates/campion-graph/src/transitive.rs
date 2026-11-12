//! Transitive closure and transitive reduction of a [`Digraph`].
//!
//! [`closure`] answers whether one node reaches another along edges, and [`reduction`]
//! picks input edges that keep the same reachability with as few edges as it can:
//!
//! ```
//! use campion_graph::transitive::{closure, reduction};
//! use campion_graph::{Digraph, EdgeId, NodeId};
//!
//! // A chain 0 → 1 → 2 with a shortcut 0 → 2.
//! let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
//!
//! let reach = closure(&graph);
//! assert!(reach.reaches(NodeId::new(0), NodeId::new(2)));
//! assert!(!reach.reaches(NodeId::new(2), NodeId::new(0)));
//!
//! assert_eq!(reduction(&graph), [EdgeId::new(0), EdgeId::new(1)]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Reachability
//!
//! Every node reaches itself, by the path of no edges, so the closure is reflexive. A
//! self-loop therefore adds nothing: it is inert, as everywhere in this crate, and the
//! reduction never keeps one. Parallel edges reach no further than one of them, so the
//! reduction keeps at most one of each group, the one with the lowest [`EdgeId`].
//!
//! The closure depends only on which edges exist, so permuting the input edges leaves
//! it unchanged.
//!
//! # The reduction
//!
//! Every edge the reduction returns is an input edge, and the closure of the returned
//! edges equals the closure of the input.
//!
//! On a graph with no cycle other than self-loops, the reduction is the unique minimal
//! one: removing any of its edges changes the closure. A graph with cycles can have many
//! minimal reductions, and finding a smallest one is NP-hard, so there the reduction
//! promises no minimality. Inside each strongly connected component it keeps a spanning
//! out-tree and a spanning in-tree, both rooted at the component's lowest node. This
//! does not need a cycle through every node of the component, which the bidirected path
//! a ↔ b ↔ c lacks.
//!
//! # The algorithm
//!
//! Both functions contract the strongly connected components with
//! [`scc::condensation`], whose numbering is a topological order. They then fill one
//! bitset row per component, sinks first. A component reaches itself and, for each edge
//! to another component in ascending order of that component, the other's row. An edge
//! whose head is already in the row is implied by an edge taken before, because any
//! component that reaches the head comes before it. The edges not implied are the
//! reduction's edges between components.
//!
//! For c components, k edges kept between them and w-bit words, this takes
//! O(n + m + c² / w + k·c / w) time for n nodes and m edges, and c² bits for the rows.
//!
//! - A. V. Aho, M. R. Garey and J. D. Ullman, The transitive reduction of a directed
//!   graph, SIAM Journal on Computing 1(2), 1972.

use crate::scc::{self, Condensation};
use crate::{ArcId, Digraph, EdgeId, NodeId, View};

/// Which nodes reach which in a [`Digraph`], from [`closure`].
#[derive(Debug, Clone)]
pub struct Closure {
    /// Each node's strongly connected component, indexed by [`NodeId`].
    labels: Vec<u32>,
    /// Per component, the components it reaches.
    rows: BitRows,
}

impl Closure {
    /// Returns whether a path, possibly of no edges, runs from `from` to `to`.
    ///
    /// Panics if the graph has no such node.
    pub fn reaches(&self, from: NodeId, to: NodeId) -> bool {
        let from = self.labels[from.index()] as usize;
        let to = self.labels[to.index()] as usize;
        self.rows.contains(from, to)
    }
}

/// Finds which nodes of `graph` reach which.
pub fn closure(graph: &Digraph) -> Closure {
    let condensed = condense(graph);
    let (rows, _) = close_dag(&condensed.graph);
    Closure {
        labels: whole_labels(&condensed),
        rows,
    }
}

/// Returns input edges of `graph`, in ascending order, whose closure equals the closure
/// of `graph`. The set is minimal when `graph` has no cycle other than self-loops, as
/// [the module](self#the-reduction) says.
pub fn reduction(graph: &Digraph) -> Vec<EdgeId> {
    let condensed = condense(graph);
    let labels = whole_labels(&condensed);
    let (_, kept) = close_dag(&condensed.graph);
    let mut edges: Vec<EdgeId> = kept
        .into_iter()
        .map(|edge| condensed.input_edges[edge.index()])
        .collect();
    edges.extend(component_tree_edges(graph, &labels, Digraph::out_arcs));
    edges.extend(component_tree_edges(graph, &labels, Digraph::in_arcs));
    edges.sort_unstable();
    edges.dedup();
    edges
}

fn condense(graph: &Digraph) -> Condensation {
    scc::condensation(graph, View::ALL).expect("a view of everything fits any graph")
}

fn whole_labels(condensed: &Condensation) -> Vec<u32> {
    condensed
        .labels
        .iter()
        .map(|label| label.expect("a condensation of the whole graph labels every node"))
        .collect()
}

/// Returns the closure rows of `dag`, whose node ids are a topological order, and the
/// edges that no other path of `dag` implies, in no particular order.
fn close_dag(dag: &Digraph) -> (BitRows, Vec<EdgeId>) {
    let count = dag.node_count() as usize;
    let mut rows = BitRows::new(count);
    let mut kept = Vec::new();
    for node in (0..dag.node_count()).rev().map(NodeId::new) {
        rows.insert(node.index(), node.index());
        // Sorted by head, so a head that another head reaches comes after it, and
        // parallel edges come together, lowest id first.
        for (&arc, &head) in dag.out_arcs(node).iter().zip(dag.out_neighbours(node)) {
            if !rows.contains(node.index(), head.index()) {
                kept.push(arc.edge());
                rows.add_row(node.index(), head.index());
            }
        }
    }
    (rows, kept)
}

/// Returns the edges of a spanning tree in each strongly connected component of `graph`
/// that `labels` gives, along the arcs that `arcs` lists. Forward arcs give out-trees and
/// backward arcs in-trees. Each tree is rooted at its component's lowest node, as the
/// search reaches no node outside the component of its root.
fn component_tree_edges(graph: &Digraph, labels: &[u32], arcs: fn(&Digraph, NodeId) -> &[ArcId]) -> Vec<EdgeId> {
    let mut reached = vec![false; graph.node_count() as usize];
    let mut pending = Vec::new();
    let mut edges = Vec::new();
    for root in (0..graph.node_count()).map(NodeId::new) {
        if reached[root.index()] {
            continue;
        }
        reached[root.index()] = true;
        pending.push(root);
        while let Some(node) = pending.pop() {
            for &arc in arcs(graph, node) {
                let head = graph.head(arc);
                if !reached[head.index()] && labels[head.index()] == labels[node.index()] {
                    reached[head.index()] = true;
                    edges.push(arc.edge());
                    pending.push(head);
                }
            }
        }
    }
    edges
}

/// A square bit matrix, one row per node of a closure.
#[derive(Debug, Clone)]
struct BitRows {
    words_per_row: usize,
    words: Vec<u64>,
}

impl BitRows {
    fn new(count: usize) -> Self {
        let words_per_row = count.div_ceil(64);
        Self {
            words_per_row,
            words: vec![0; words_per_row * count],
        }
    }

    fn contains(&self, row: usize, column: usize) -> bool {
        self.words[row * self.words_per_row + column / 64] & (1 << (column % 64)) != 0
    }

    fn insert(&mut self, row: usize, column: usize) {
        self.words[row * self.words_per_row + column / 64] |= 1 << (column % 64);
    }

    /// Sets in row `target` every bit of row `source`, which comes after it.
    fn add_row(&mut self, target: usize, source: usize) {
        let width = self.words_per_row;
        let (before, from) = self.words.split_at_mut(source * width);
        let into = &mut before[target * width..][..width];
        for (word, &bits) in into.iter_mut().zip(&from[..width]) {
            *word |= bits;
        }
    }
}
