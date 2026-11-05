//! Global minimum cuts of undirected graphs.
//!
//! A cut splits the nodes of a [`Graph`] into two nonempty sets, and its value is the
//! total weight of the edges between them. A global minimum cut has the lowest value
//! of all cuts, with no terminals named.
//!
//! [`Instance`] takes a graph and a weight per [`EdgeId`], and [`global_minimum_cut`]
//! solves it. Any [`Cost`] type serves.
//!
//! - Parallel edges add up.
//! - A self-loop is inert. It never crosses a cut, whatever its weight.
//! - A weight of zero hides an edge, so a solve needs no [`View`](crate::View).
//! - A disconnected graph has a cut of zero, and so does a graph that only edges of
//!   weight zero connect.
//! - An infinite weight means an edge that may not be cut. If every cut holds such an
//!   edge, the outcome is [`CutOutcome::Infeasible`], which is exactly when the infinite
//!   edges connect all the nodes.
//! - A graph of fewer than two nodes has no cut, which is [`CutError::TooFewNodes`].
//!
//! The result is a function of the input, so a repeated call returns the same result.
//! Permuting the edges can change which of several tied cuts wins. With `i64` the value
//! stays the same. With `f64` it can differ by rounding, as [its section](self#f64) says.
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Stoer and Wagner's algorithm. A phase starts at the group that holds node 0 and
//! keeps adding the group most strongly attached to those already added. The last group
//! added is then separated from the rest by a minimum cut between the last two, so the
//! phase records that cut and merges those two: any better cut keeps them together. The
//! lightest cut any phase records is a global minimum.
//!
//! Contraction lives in a label per node, and the graph never changes. Merging relabels
//! the nodes of one group, and a phase reads the original arcs through the labels, so
//! parallel edges add up without being merged. Attachments sit in a [`FourAryHeap`],
//! which has no decrease-key, so a phase pushes each change and skips stale items. That
//! takes O(nm log m) time for n nodes and m edges, rather than the O(nm + n² log n) of
//! Stoer and Wagner's Fibonacci heap.
//!
//! Infinite edges join their ends into groups before the first phase, so an infinite
//! weight never enters a sum and no phase can cut such an edge. A phase that runs out
//! of attached groups has found a set that no edge of positive weight leaves, so the
//! search stops there with a cut of zero.
//!
//! - M. Stoer and F. Wagner, A simple min-cut algorithm, Journal of the ACM 44(4), 1997.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses weights that could reach the end of the
//! range, as [`CutError::Overflow`], even when the cut would fit. With T the total of
//! the finite weights of edges that are not self-loops, 2T must stay finite. So the
//! largest `i64` total accepted is 2⁶² − 1. Infinite weights and self-loops do not count
//! towards T.
//!
//! Every sum of a solve, an attachment or a cut's value, adds distinct finite edges, so
//! it is at most T. The doubling is a margin for `f64`, whose sums depend on their order:
//! the check sums in id order and a phase in another, and with fewer than 2³² terms
//! rounding moves a sum by far less than a factor of two. Both cost types share the one
//! rule.
//!
//! # `f64`
//!
//! The search only adds and compares, so it never meets the drift of adding and then
//! subtracting. Its sums still round, so it can prefer a cut that is heavier than the
//! lightest by a rounding error. The result is a true global minimum, and every sum
//! exact, when the weights are integers with T below 2⁵³. Otherwise "minimum" in these
//! pages means minimum up to rounding.
//!
//! The reported value is summed in ascending edge id order, as the checker sums it, so
//! the check of a result repeats exactly whatever the weights are.
//!
//! # Checking
//!
//! [`Instance`] reads the raw input and shares nothing with the search. Its
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms that a
//! claim is a cut and recomputes its value. It does **not** prove the cut minimum,
//! because a global cut has no compact witness of that. The evidence is differential:
//! tests compare the search with [`brute_force::global_minimum_cut`] and with the
//! smallest s-t cut from [`flow`](crate::flow) over all pairs of nodes.
//!
//! [`Instance::check_infinite_edges`] does prove an infeasible outcome, on `i64` and on
//! `f64` alike, because it adds nothing: every cut must cross a set of edges that
//! connects all the nodes.
//!
//! [`brute_force::global_minimum_cut`]: crate::brute_force::global_minimum_cut
//! [`FourAryHeap`]: crate::FourAryHeap

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::{EdgeId, Graph, NodeId};

mod check;
mod stoer_wagner;

pub use check::Violation;
pub use stoer_wagner::global_minimum_cut;

/// A global minimum cut, up to rounding on `f64` as the
/// [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalCut<C> {
    /// Per node, whether it is on the side of the cut that does not hold node 0. Both
    /// sides are nonempty.
    pub side: Vec<bool>,
    /// The total weight of the edges that cross the cut, summed in ascending id order.
    pub value: C,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum CutOutcome<C> {
    /// A global minimum cut.
    Optimal(GlobalCut<C>),
    /// Every cut holds an infinite edge. `edges` holds infinite edges, in ascending id
    /// order, that form a spanning tree of the graph.
    Infeasible { edges: Vec<EdgeId> },
}

/// A graph with validated weights, which is what a solve takes and what a claimed cut
/// is checked against.
///
/// It borrows both, so one graph can serve many weightings. Building one allocates
/// nothing. The adapter in `runner` uses the file's owned `WeightedGraph`, because a
/// runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Graph,
    weights: &'a [C],
}

impl<'a, C: Cost> Instance<'a, C> {
    /// Checks that `graph` has at least two nodes, and that `weights` holds one valid
    /// weight per edge, all of them in the range the [module documentation](self#range)
    /// gives.
    pub fn new(graph: &'a Graph, weights: &'a [C]) -> Result<Self, CutError> {
        confirm_weights(graph, weights)?;
        if graph.node_count() < 2 {
            return Err(CutError::TooFewNodes {
                nodes: graph.node_count(),
            });
        }
        confirm_range(graph, weights)?;
        Ok(Self { graph, weights })
    }

    /// Returns the number of nodes.
    pub(crate) fn node_count(&self) -> u32 {
        self.graph.node_count()
    }

    /// Returns the two ends of every edge, indexed by [`EdgeId`].
    pub(crate) fn edges(&self) -> &'a [[NodeId; 2]] {
        self.graph.edges()
    }

    /// Returns the weight of every edge, indexed by [`EdgeId`].
    pub(crate) fn weights(&self) -> &'a [C] {
        self.weights
    }
}

fn confirm_weights<C: Cost>(graph: &Graph, weights: &[C]) -> Result<(), CutError> {
    if weights.len() != graph.edges().len() {
        return Err(CutError::WeightCount {
            expected: graph.edge_count(),
            weights: weights.len(),
        });
    }
    let is_refused = |weight: &C| !weight.is_valid() || *weight < C::ZERO;
    match weights.iter().position(is_refused) {
        Some(position) => Err(CutError::InvalidWeight {
            edge: EdgeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

/// Confirms the rule of the [module documentation](self#range).
fn confirm_range<C: Cost>(graph: &Graph, weights: &[C]) -> Result<(), CutError> {
    let total = zip(graph.edges(), weights)
        .filter(|&(&[first, second], weight)| first != second && !weight.is_infinite())
        .fold(C::ZERO, |sum, (_, &weight)| sum.plus(weight));
    if total.plus(total).is_infinite() {
        return Err(CutError::Overflow);
    }
    Ok(())
}

/// The reason a graph and its weights were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutError {
    /// There is not exactly one weight per edge.
    WeightCount { expected: u32, weights: usize },
    /// This edge's weight is NaN, negative infinity or negative, even on a self-loop.
    InvalidWeight { edge: EdgeId },
    /// A graph of fewer than two nodes has no cut.
    TooFewNodes { nodes: u32 },
    /// The weights are past the range the [module documentation](self#range) gives.
    Overflow,
}

impl Display for CutError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { expected, weights } => {
                write!(formatter, "{weights} weights do not match {expected} edges")
            }
            Self::InvalidWeight { edge } => write!(formatter, "the weight of edge {} is not valid", edge.index()),
            Self::TooFewNodes { nodes } => write!(formatter, "a graph of {nodes} nodes has no cut"),
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for CutError {}
