//! Minimum spanning forests.
//!
//! A spanning forest holds one spanning tree per connected component, so a
//! disconnected graph is not an error. Three algorithms return the edges of least
//! total weight: [`minimum_spanning_forest`] uses Kruskal's algorithm,
//! [`filter_kruskal`] Filter-Kruskal and [`prim`] Prim's algorithm with a heap.
//! They agree exactly, so what follows holds for all three. [`dense_prim`] takes a
//! cost matrix instead of a [`Graph`], and it has rules of its own.
//!
//! Weights are a slice indexed by [`EdgeId`], with any [`Cost`] type:
//!
//! - An infinite weight forbids its edge, so the edge is absent. Removing it may
//!   split a component in two.
//! - A self-loop is inert and never joins a forest.
//! - NaN and negative infinity are refused as [`ForestError::InvalidWeight`].
//!
//! Choosing edges only compares weights. Ties go by edge id, so edges are ordered
//! by (cost, edge id). That order is strict, because ids are distinct, and a
//! matroid has one minimum basis under a strict order. Every algorithm that uses
//! this order returns the same edges, and those edges have the same total, because
//! it is summed in one order. Edge ids follow input order, so permuting
//! the input may change which of several tied edges wins, and only the weight of
//! the forest stays the same. In `f64` the reported total can still differ by
//! rounding, because it is summed in edge id order.
//!
//! # Totals
//!
//! For lexicographic costs the sum of the selected edges' largest absolute
//! components must stay below `i64::MAX`, which bounds every intermediate sum.
//!
//! Only the reported weight needs arithmetic, and it is summed in edge id order,
//! so an `f64` total repeats exactly. [`Cost::plus`] saturates, so the total has
//! two parts, the non-negative weights and the magnitudes of the negative ones,
//! and [`ForestError::Overflow`] reports a part that reaches the magnitude of
//! [`Cost::INFINITY`]. Each part is judged alone, so a total is refused even if
//! the parts would cancel. With `i64` a forest holding `i64::MIN` or
//! `i64::MIN + 1` overflows, and the lowest total accepted is `i64::MIN + 2`. Only
//! the forest is summed, so edges outside it can be as heavy as they like.
//!
//! # Checking
//!
//! [`Instance`] implements [`SolutionChecker`](campion_core::SolutionChecker) for
//! claimed forests. A forest is its own certificate, so the checker needs nothing
//! else, and it rejects a forest that is not minimum. It accepts any minimum
//! forest, not only the one the tie rule picks.
//!
//! # Related trees
//!
//! [`minimum_one_tree`] builds the 1-tree of the Held-Karp bound on Kruskal's
//! algorithm, with the same weight rules. [`random_spanning_tree`] ignores weights
//! and draws a spanning tree uniformly at random, by Wilson's algorithm.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::{EdgeId, Graph, UnionFind};

mod check;
mod filter_kruskal;
mod one_tree;
mod prim;
mod wilson;

pub use check::Violation;
pub use filter_kruskal::filter_kruskal;
pub use one_tree::{OneTree, OneTreeError, minimum_one_tree};
pub use prim::{DenseForestError, ParentForest, dense_prim, prim};
pub use wilson::{DisconnectedGraph, random_spanning_tree};

/// A minimum spanning forest.
#[derive(Debug, Clone, PartialEq)]
pub struct Forest<C> {
    /// The forest's edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`.
    pub weight: C,
}

/// Finds the minimum spanning forest of `graph` with Kruskal's algorithm, as the
/// [module documentation](self) describes. `weights` has one weight per edge,
/// indexed by [`EdgeId`].
///
/// This takes O(m log m) time for m edges.
///
/// ```
/// use campion_graph::spanning::minimum_spanning_forest;
/// use campion_graph::{EdgeId, Graph};
///
/// // Two components, the first with a parallel edge of equal weight.
/// let graph = Graph::from_edges(4, &[0, 0, 2], &[1, 1, 3])?;
///
/// let forest = minimum_spanning_forest(&graph, &[5_i64, 5, -1])?;
///
/// assert_eq!(forest.edges, [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(forest.weight, 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_spanning_forest<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<Forest<C>, ForestError> {
    let instance = Instance::new(graph, weights)?;
    let mut edges = instance.candidates();
    edges.sort_unstable_by(|&first, &second| instance.edge_order(first, second));

    let mut sets = UnionFind::new(graph.node_count());
    edges.retain(|&edge| {
        let [first, second] = graph.ends(edge);
        sets.union(first, second)
    });
    forest_of(edges, weights)
}

/// Returns the forest of `edges`, which may be in any order.
fn forest_of<C: Cost + Copy>(mut edges: Vec<EdgeId>, weights: &[C]) -> Result<Forest<C>, ForestError> {
    edges.sort_unstable();
    let weight = checked_total(edges.iter().map(|edge| weights[edge.index()])).ok_or(ForestError::Overflow)?;
    Ok(Forest { edges, weight })
}

/// A graph with validated weights, which is the model that a claimed forest is
/// checked against.
///
/// It borrows both, so one graph can serve many weightings. The adapters in
/// `runner` have an owned instance type of their own, the file's `WeightedGraph`,
/// because a runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Graph,
    weights: &'a [C],
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `weights` holds one valid weight per edge of `graph`.
    pub fn new(graph: &'a Graph, weights: &'a [C]) -> Result<Self, ForestError> {
        let edges = graph.edge_count() as usize;
        if weights.len() != edges {
            return Err(ForestError::WeightCount {
                edges,
                weights: weights.len(),
            });
        }
        if let Some(position) = weights.iter().position(|weight| !weight.is_valid()) {
            return Err(ForestError::InvalidWeight {
                edge: EdgeId::new(position as u32),
            });
        }
        Ok(Self { graph, weights })
    }

    /// Returns the edges that a forest may use, in id order: those that are
    /// neither self-loops nor infinite.
    pub(crate) fn candidates(&self) -> Vec<EdgeId> {
        (0..self.graph.edge_count())
            .map(EdgeId::new)
            .filter(|&edge| {
                let [first, second] = self.graph.ends(edge);
                first != second && !self.weights[edge.index()].is_infinite()
            })
            .collect()
    }

    /// Orders two edges by (cost, edge id), the tie rule of every spanning
    /// algorithm.
    pub(crate) fn edge_order(&self, first: EdgeId, second: EdgeId) -> Ordering {
        let (first_cost, second_cost) = (self.weights[first.index()], self.weights[second.index()]);
        first_cost
            .partial_cmp(&second_cost)
            .expect("the order is total on validated costs")
            .then(first.cmp(&second))
    }
}

/// The reason a forest could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ForestError {
    /// The weight slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The edge's weight is NaN or negative infinity.
    InvalidWeight { edge: EdgeId },
    /// The total weight does not fit in the cost type, as the
    /// [module documentation](self#totals) describes.
    Overflow,
}

impl Display for ForestError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::InvalidWeight { edge } => write!(formatter, "edge {} has an invalid weight", edge.index()),
            Self::Overflow => write!(formatter, "the total weight overflows the cost type"),
        }
    }
}

impl Error for ForestError {}

/// Sums `costs`, none of which may be infinite, or returns `None` if the sum
/// could have saturated, as the [module documentation](self#totals) describes.
pub(crate) fn checked_total<C: Cost + Copy>(costs: impl Iterator<Item = C>) -> Option<C> {
    let mut remaining = i64::MAX as u64 - 1;
    let mut gains = C::ZERO;
    let mut losses = C::ZERO;
    for cost in costs {
        remaining = remaining.checked_sub(crate::component_magnitude(cost))?;
        if cost < C::ZERO {
            losses = losses.plus(C::ZERO.minus(cost));
        } else {
            gains = gains.plus(cost);
        }
    }
    (!gains.is_infinite() && !losses.is_infinite()).then(|| gains.minus(losses))
}
