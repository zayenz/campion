//! Minimum cuts between all pairs of nodes of an undirected graph.
//!
//! A cut tree is a tree on the nodes of a [`Graph`], with a value on each tree edge.
//! Taking away a tree edge splits the tree in two, and those two sets of nodes are a
//! minimum cut between the ends of that edge, whose value is the value on the edge. So
//! the minimum cut between any two nodes is the lightest tree edge on the path between
//! them, and n − 1 maximum flows answer all n(n − 1)/2 pairs.
//!
//! [`Instance`] takes a graph and a weight per [`EdgeId`], and
//! [`minimum_cut_tree`] solves it. Any [`Cost`] type serves.
//!
//! - Parallel edges add up.
//! - A self-loop is inert. It never crosses a cut, whatever its weight.
//! - A weight of zero hides an edge, so a solve needs no [`View`].
//! - A disconnected graph gets a tree all the same, whose edges of value zero join its
//!   components.
//! - A graph of no nodes or one node has a tree of no edges and a total of zero.
//! - A negative or infinite weight is [`CutTreeError::InvalidWeight`], even on a
//!   self-loop. [`cut`](crate::cut) and [`flow`] read an infinite weight as
//!   an edge that may not be cut, but a tree needs a finite value for every pair.
//!
//! The result is a function of the input, so a repeated call returns the same result.
//! Permuting the edges can change the tree when cuts tie, but not its total, or the value
//! of any pair, on `i64`. A cut tree is a maximum spanning tree of the values of all
//! pairs, because each pair's value is at most every tree edge on its path, and all
//! maximum spanning trees weigh the same. On `f64` these can differ by rounding, as
//! [its section](self#f64) says.
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Gusfield's algorithm, in the form that gives a cut tree rather than only an equivalent
//! flow tree. Every node starts as a child of node 0. Each node `s` after the first then
//! takes one minimum cut against its current parent `t`, on the original graph, with no
//! contraction. Children of `t` on the side of `s` move to `s`. If the parent of `t` is
//! on that side too, `s` takes the place of `t` in the tree, and `t` becomes a child of
//! `s`. Node 0 stays the root, because it starts out as its own parent and is never on
//! the side of `s` when it is `t`.
//!
//! All n − 1 flows share one [`FlowWorkspace`](crate::flow::FlowWorkspace), so that takes
//! n − 1 runs of Dinitz's algorithm and O(n²) time besides.
//!
//! - D. Gusfield, Very simple methods for all pairs network flow analysis, SIAM Journal
//!   on Computing 19(1), 1990.
//! - R. E. Gomory and T. C. Hu, Multi-terminal network flows, Journal of the Society for
//!   Industrial and Applied Mathematics 9(4), 1961.
//!
//! # Range
//!
//! Entry applies the rule of [`flow`](crate::flow#range): with T the total of the weights
//! of edges that are not self-loops, 4T must stay finite, or the outcome is
//! [`CutTreeError::Overflow`]. So the largest `i64` total accepted is 2⁶¹ − 1. For a
//! lexicographic cost that rule also bounds each component on its own, with T the sum of
//! the largest absolute component of each such weight.
//!
//! That also covers [`CutTree::total`], although it adds n − 1 cuts. The cut around a
//! child alone separates it from its parent, so a tree edge's value is at most the weight
//! around its child. The children are distinct, and each edge of the graph has two ends,
//! so the total is at most 2T.
//!
//! # `f64`
//!
//! The flows follow [their own section](crate::flow#f64), so rounding can move a value
//! and change which cut a flow finds. "Minimum" in these pages then means minimum up to
//! rounding. When the weights are integers with 2T below 2⁵³, every value, the total of a
//! cut tree and every result of [`Instance::check_minimum`] are exact. So is the
//! [`SolutionChecker`]'s comparison of each value with its cut, but the sum it returns can
//! round, because a spanning tree that is no cut tree can total (n − 1)T. Otherwise the
//! checks compare exactly and are advisory: they can refuse a good tree and accept a bad
//! one, and they prove nothing.
//!
//! # Checking
//!
//! [`Instance`] reads the raw input. Its [`SolutionChecker`]
//! implementation shares nothing with the search. It confirms that a claim is a spanning
//! tree, recomputes the cut each tree edge induces, and confirms that the edge has that
//! value. It does **not** prove the tree a cut tree, because each cut only bounds a value
//! from above.
//!
//! [`Instance::check_minimum`] does prove that, on `i64` and on `f64` as
//! [the section above](self#f64) says. It runs a fresh flow between the ends of each tree
//! edge, confirms the flow with the checker of [`flow`], and requires that
//! flow's value of the edge. A flow and a cut of equal value make that cut minimum for
//! the edge's ends. For any other pair, the lightest edge on the path induces a cut
//! between them, and a cut lighter than that edge would separate the ends of some edge on
//! the path, so the path's lightest edge is their value too.
//!
//! [`SolutionChecker`]: campion_core::SolutionChecker
//! [`View`]: crate::View

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::flow::{self, Network};
use crate::{EdgeId, Graph, NodeId};

mod check;
mod gusfield;

pub use check::Violation;
pub use gusfield::minimum_cut_tree;

/// One edge of a [`CutTree`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeEdge<C> {
    /// The end further from node 0, which is the root of the tree.
    pub child: NodeId,
    /// The end nearer to node 0.
    pub parent: NodeId,
    /// The value of a minimum cut between the two ends, up to rounding on `f64`.
    pub value: C,
}

/// A cut tree, up to rounding on `f64` as the [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct CutTree<C> {
    /// The tree's edges in ascending order of child, so that `edges[i]` has node `i + 1`
    /// as its child. Every node but node 0 is a child once.
    pub edges: Vec<TreeEdge<C>>,
    /// The sum of the values of `edges`, in that order.
    pub total: C,
}

impl<C: Cost + Copy> CutTree<C> {
    /// Returns the value of a minimum cut between `first` and `second`, up to rounding on
    /// `f64`, which is the lightest edge on the tree path between them. Returns `None` if
    /// they are one node or if the tree does not hold them both.
    ///
    /// ```
    /// use campion_graph::cut_tree::{Instance, minimum_cut_tree};
    /// use campion_graph::{Graph, NodeId};
    ///
    /// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let tree = minimum_cut_tree(&Instance::new(&path, &[4_i64, 1])?);
    ///
    /// assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(1)), Some(4));
    /// assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(2)), Some(1));
    /// assert_eq!(tree.minimum_cut(NodeId::new(2), NodeId::new(2)), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn minimum_cut(&self, first: NodeId, second: NodeId) -> Option<C> {
        if first == second || first.index() > self.edges.len() || second.index() > self.edges.len() {
            return None;
        }
        let mut lightest_from_first = vec![None; self.edges.len() + 1];
        let mut lightest = C::INFINITY;
        let mut node = first;
        loop {
            lightest_from_first[node.index()] = Some(lightest);
            let Some(edge) = self.edge_above(node) else {
                break;
            };
            lightest = lower(lightest, edge.value);
            node = edge.parent;
        }

        let mut lightest = C::INFINITY;
        let mut node = second;
        loop {
            if let Some(from_first) = lightest_from_first[node.index()] {
                return Some(lower(lightest, from_first));
            }
            let edge = self.edge_above(node).expect("the root is above both nodes");
            lightest = lower(lightest, edge.value);
            node = edge.parent;
        }
    }

    /// Returns, per node, whether it is in the subtree of `child`. That is the minimum
    /// cut of the tree edge above `child`, up to rounding on `f64`. Returns `None` if no
    /// tree edge has that child.
    ///
    /// ```
    /// use campion_graph::cut_tree::{Instance, minimum_cut_tree};
    /// use campion_graph::{Graph, NodeId};
    ///
    /// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let tree = minimum_cut_tree(&Instance::new(&path, &[4_i64, 1])?);
    ///
    /// assert_eq!(tree.side(NodeId::new(2)), Some(vec![false, false, true]));
    /// assert_eq!(tree.side(NodeId::new(0)), None);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn side(&self, child: NodeId) -> Option<Vec<bool>> {
        self.edge_above(child)?;
        let mut children = vec![Vec::new(); self.edges.len() + 1];
        for edge in &self.edges {
            children[edge.parent.index()].push(edge.child);
        }
        let mut side = vec![false; children.len()];
        let mut pending = vec![child];
        while let Some(node) = pending.pop() {
            side[node.index()] = true;
            pending.extend(&children[node.index()]);
        }
        Some(side)
    }

    /// Returns the edge from `node` to its parent, which the root and an unknown node
    /// lack.
    fn edge_above(&self, node: NodeId) -> Option<&TreeEdge<C>> {
        self.edges.get(node.index().checked_sub(1)?)
    }
}

fn lower<C: Cost + Copy>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

/// A graph with validated weights, which is what a solve takes and what a claimed tree is
/// checked against.
///
/// It borrows both, so one graph can serve many weightings. Building one allocates
/// nothing. The adapter in `runner` uses the file's owned `WeightedGraph`, because a
/// runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Graph,
    weights: &'a [C],
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `weights` holds one finite, non-negative weight per edge of `graph`,
    /// all of them in the range the [module documentation](self#range) gives.
    pub fn new(graph: &'a Graph, weights: &'a [C]) -> Result<Self, CutTreeError> {
        confirm_weights(graph, weights)?;
        flow::confirm_range(Network::Undirected(graph), weights).map_err(|_| CutTreeError::Overflow)?;
        Ok(Self { graph, weights })
    }

    /// Returns the flow network between `source` and `sink`, which must be two different
    /// nodes. Entry has already confirmed its capacities.
    fn network(&self, source: NodeId, sink: NodeId) -> flow::Instance<'a, C> {
        flow::Instance::undirected(self.graph, self.weights, source, sink)
            .expect("entry confirmed the weights, and the caller the terminals")
    }
}

fn confirm_weights<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<(), CutTreeError> {
    if weights.len() != graph.edges().len() {
        return Err(CutTreeError::WeightCount {
            expected: graph.edge_count(),
            weights: weights.len(),
        });
    }
    let is_refused = |weight: &C| !weight.is_valid() || weight.is_infinite() || *weight < C::ZERO;
    match weights.iter().position(is_refused) {
        Some(position) => Err(CutTreeError::InvalidWeight {
            edge: EdgeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

/// The reason a graph and its weights were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutTreeError {
    /// There is not exactly one weight per edge.
    WeightCount { expected: u32, weights: usize },
    /// This edge's weight is NaN, infinite or negative, even on a self-loop.
    InvalidWeight { edge: EdgeId },
    /// The weights are past the range the [module documentation](self#range) gives.
    Overflow,
}

impl Display for CutTreeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { expected, weights } => {
                write!(formatter, "{weights} weights do not match {expected} edges")
            }
            Self::InvalidWeight { edge } => write!(formatter, "the weight of edge {} is not valid", edge.index()),
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for CutTreeError {}
