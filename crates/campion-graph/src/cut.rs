//! Global minimum cuts of graphs and digraphs.
//!
//! A cut splits the nodes into two nonempty sets, and its value is the total weight of the
//! edges that cross it. A global minimum cut has the lowest value of all cuts, with no
//! terminals named.
//!
//! - On a [`Graph`] an edge crosses when its ends are on different sides. [`Instance`]
//!   takes a graph and a weight per [`EdgeId`], and [`global_minimum_cut`] solves it by
//!   [Stoer and Wagner's algorithm](self#stoer-wagner).
//! - On a [`Digraph`] a cut has a direction, and only the edges that leave the first set
//!   for the second cross it. [`Network`] takes a digraph, or a graph, and a capacity per
//!   [`EdgeId`], and [`hao_orlin`] solves it by [Hao and Orlin's algorithm](self#hao-orlin).
//!   On a graph it finds the value that Stoer and Wagner's does.
//!
//! A [`GlobalCut`] names the second set, the one the crossing edges enter. Any [`Cost`]
//! type serves, and "weight" and "capacity" mean the same here.
//!
//! - Parallel edges add up.
//! - A self-loop is inert. It never crosses a cut, whatever its weight.
//! - A weight of zero hides an edge, so a solve needs no [`View`](crate::View).
//! - A disconnected graph has a cut of zero, and so does a graph that only edges of
//!   weight zero connect. On a digraph, so does any set of nodes that no edge of positive
//!   capacity leaves.
//! - An infinite weight means an edge that may not be cut. If every cut holds such an
//!   edge, the outcome is [`CutOutcome::Infeasible`]. On a graph that is exactly when the
//!   infinite edges connect all the nodes, and on a digraph when their forward arcs
//!   connect every node to every other.
//! - A graph of fewer than two nodes has no cut, which is [`CutError::TooFewNodes`].
//!
//! The result is a function of the input, so a repeated call returns the same result.
//! Permuting the edges can change which of several tied cuts wins. With `i64` the value
//! stays the same. With `f64` it can differ by rounding, as [its section](self#f64) says.
//!
//! These solves run to completion, so they take no limits.
//!
//! # Stoer-Wagner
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
//! # Hao-Orlin
//!
//! Hao and Orlin's algorithm finds the lightest cut whose first set holds node 0, at the
//! cost of one maximum flow. It runs push-relabel, as
//! [`flow::push_relabel`] does with the highest label first,
//! from a source set S, which starts as node 0, towards a sink t. Once no node but t holds
//! excess, the awake nodes W, which hold t, are the second set of a minimum cut between S
//! and t, so the phase records the value of the arcs that enter W. Then t joins S, which
//! saturates its arcs, and the next sink is the first awake node of the least label.
//! Every node but node 0 is the sink of one phase. A cut whose first set holds node 0
//! separates it from the first sink outside that set, so the lightest cut recorded is the
//! minimum among such cuts.
//!
//! Labels never decrease from one phase to the next, which is what bounds the work by
//! that of one flow, O(n²√m) with the highest label first. A node that can no longer reach
//! the sink goes dormant instead of up to the top label, keeping its label. Three rules
//! set such nodes aside, each as a new layer of dormant nodes:
//!
//! - **Gap.** When a relabelling would leave no awake node at some label, every awake
//!   node at that label or above.
//! - **No open arc.** A node with no arc of residual capacity to an awake node.
//! - **Global relabelling.** A breadth-first search from the sink along open arcs through
//!   the awake nodes sets each label to the sink's label plus the distance, and sets aside
//!   the nodes it does not reach. It starts each run and recurs at hi_pr's frequency, as in
//!   push-relabel.
//!
//! No open arc leads from a layer to a later layer or to the awake nodes, so a layer never
//! changes a recorded cut. When the awake nodes run out, the latest layer wakes, and a
//! global relabelling from its first node of least label starts the next phase. Every
//! awake label lies within the count of awake nodes above the sink's, and a woken layer
//! keeps that bound, so every label stays below the node count.
//!
//! On a digraph a second run finds the cuts whose second set holds node 0, on reversed
//! residuals. On a graph a cut's value is the same either way, so one run suffices.
//!
//! Infinite capacities need a stand-in, because excess must be finite. A breadth-first
//! search along infinite arcs comes first, forward from node 0 and backward into it. If
//! both reach every node, the outcome is infeasible, with the edges of the two searches'
//! trees. Otherwise the nodes that the forward search reaches, or else those that the
//! backward search does not, are a set that no infinite edge leaves, so its cut is at most
//! T, the total of the [range](self#range). That cut is the first candidate. The runs then
//! count each infinite capacity as 2T, so a cut through an infinite edge costs more than
//! the candidate whenever T is positive, and when T is zero no cut beats the candidate's
//! zero.
//!
//! Ties go to that candidate, then to the run from node 0, then to the earliest phase.
//!
//! - J. Hao and J. B. Orlin, A faster algorithm for finding the minimum cut in a directed
//!   graph, Journal of Algorithms 17(3), 1994.
//! - The `hao_orlin.h` of the LEMON library, whose dormant layers are the model here. The
//!   design is followed, and no code is ported.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses weights that could reach the end of the
//! range, as [`CutError::Overflow`], even when the cut would fit. Let T be the total of
//! the finite weights of edges that are not self-loops. Infinite weights and self-loops do
//! not count towards T.
//!
//! For [`Instance`], 2T must stay finite, so the largest `i64` total accepted is 2⁶² − 1.
//! Every sum of a Stoer-Wagner solve, an attachment or a cut's value, adds distinct finite
//! edges, so it is at most T.
//!
//! For [`Network`], let T' be T plus 2T for each infinite edge that is not a self-loop,
//! the total that the runs of Hao-Orlin see. Then 4T' must stay finite, so with no
//! infinite edge the largest `i64` total accepted is 2⁶¹ − 1. All excess comes from
//! saturating the arcs out of the source set, and an edge's flow is at most its capacity,
//! so every excess is at most T', and every residual and every sum of a cut at most 2T'.
//!
//! For a lexicographic cost both rules also bound each component on its own, because
//! [`Cost::plus`] saturates only the leading one and a small leading component can hide
//! a large trailing one. With T taken as the sum of the largest absolute component of
//! each finite edge that is not a self-loop, 2T for [`Instance`] and 4T' for [`Network`]
//! must stay below `i64::MAX`, or the outcome is [`CutError::Overflow`].
//!
//! The last doubling of each rule is a margin for `f64`, whose sums depend on their order:
//! the check sums in id order and a search in another, and with fewer than 2³² terms
//! rounding moves a sum by far less than a factor of two. Both cost types share each rule.
//!
//! # `f64`
//!
//! Stoer-Wagner only adds and compares, so it never meets the drift of adding and then
//! subtracting. Its sums still round, so it can prefer a cut that is heavier than the
//! lightest by a rounding error. The result is a true global minimum, and every sum
//! exact, when the weights are integers with T below 2⁵³.
//!
//! Hao-Orlin pushes, and so subtracts, as push-relabel does. It uses no tolerance and it
//! terminates for push-relabel's reasons: a push moves the smaller of an excess and a
//! residual, and whichever set the amount reaches exact zero, while the other stays
//! positive. Rounding can make it prefer a cut that is heavier than the lightest by a
//! little. The result is a true global minimum, and every sum exact, when the capacities
//! are integers with 2T' below 2⁵³.
//!
//! Otherwise "minimum" in these pages means minimum up to rounding. The reported value is
//! summed in ascending edge id order, as the checker sums it, so the check of a result
//! repeats exactly whatever the weights are.
//!
//! # Checking
//!
//! [`Instance`] and [`Network`] read the raw input and share nothing with the searches.
//! Their [`SolutionChecker`](campion_core::SolutionChecker) implementations confirm that
//! a claim is a cut and recompute its value. They do **not** prove the cut minimum,
//! because a global cut has no compact witness of that. The evidence is differential:
//! tests compare Stoer-Wagner with [`brute_force::global_minimum_cut`] and with the
//! smallest s-t cut from [`flow`] over all pairs of nodes, and Hao-Orlin with
//! [`brute_force::directed_global_minimum_cut`], with the least s-t cut from node 0 to
//! every other node and back, and with Stoer-Wagner on graphs.
//!
//! [`Instance::check_infinite_edges`] and [`Network::check_infinite_edges`] do prove an
//! infeasible outcome, on `i64` and on `f64` alike, because they add nothing: every cut
//! must cross a set of infinite edges that connects every node to every other.
//!
//! [`brute_force::global_minimum_cut`]: crate::brute_force::global_minimum_cut
//! [`brute_force::directed_global_minimum_cut`]: crate::brute_force::directed_global_minimum_cut
//! [`FourAryHeap`]: crate::FourAryHeap

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::{Digraph, EdgeId, Graph, NodeId, flow};

mod check;
mod hao_orlin;
mod stoer_wagner;

pub use check::Violation;
pub use hao_orlin::hao_orlin;
pub use stoer_wagner::global_minimum_cut;

/// A global minimum cut, up to rounding on `f64` as the
/// [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalCut<C> {
    /// Per node, whether it is on the side of the cut that the crossing edges enter. Both
    /// sides are nonempty. [`global_minimum_cut`], and [`hao_orlin`] on a graph, put
    /// node 0 on the side of `false`.
    pub side: Vec<bool>,
    /// The total weight of the edges that cross the cut, summed in ascending id order. On
    /// a digraph those are the edges from the side of `false` to the side of `true`.
    pub value: C,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum CutOutcome<C> {
    /// A global minimum cut.
    Optimal(GlobalCut<C>),
    /// Every cut holds an infinite edge. `edges` holds infinite edges, in ascending id
    /// order, along which every node reaches every other. From [`global_minimum_cut`]
    /// they form a spanning tree of the graph. On a digraph they lead along their forward
    /// arcs only.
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

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `graph` has at least two nodes, and that `weights` holds one valid
    /// weight per edge, all of them in the range the [module documentation](self#range)
    /// gives.
    pub fn new(graph: &'a Graph, weights: &'a [C]) -> Result<Self, CutError> {
        confirm_weights(graph.edges(), weights)?;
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

/// A graph or a digraph with validated capacities, which is what [`hao_orlin`] takes and
/// what a claimed cut is checked against.
///
/// It borrows both, so one graph can serve many capacities. Building one allocates
/// nothing. The adapter in `runner` uses the file's owned graph and weights, because a
/// runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Network<'a, C> {
    network: flow::Network<'a>,
    capacities: &'a [C],
}

impl<'a, C: Cost + Copy> Network<'a, C> {
    /// Checks that `graph` has at least two nodes, and that `capacities` holds one valid
    /// capacity per edge, all of them in the range the [module documentation](self#range)
    /// gives for a network.
    pub fn directed(graph: &'a Digraph, capacities: &'a [C]) -> Result<Self, CutError> {
        Self::new(flow::Network::Directed(graph), capacities)
    }

    /// Checks an undirected network, as [`directed`](Self::directed) does.
    pub fn undirected(graph: &'a Graph, capacities: &'a [C]) -> Result<Self, CutError> {
        Self::new(flow::Network::Undirected(graph), capacities)
    }

    fn new(network: flow::Network<'a>, capacities: &'a [C]) -> Result<Self, CutError> {
        confirm_weights(network.edges(), capacities)?;
        if network.node_count() < 2 {
            return Err(CutError::TooFewNodes {
                nodes: network.node_count(),
            });
        }
        confirm_network_range(network, capacities)?;
        Ok(Self { network, capacities })
    }

    /// Returns the number of nodes.
    pub(crate) fn node_count(&self) -> u32 {
        self.network.node_count()
    }

    /// Returns the two ends of every edge, indexed by [`EdgeId`].
    pub(crate) fn edges(&self) -> &'a [[NodeId; 2]] {
        self.network.edges()
    }

    /// Returns the capacity of every edge, indexed by [`EdgeId`].
    pub(crate) fn capacities(&self) -> &'a [C] {
        self.capacities
    }

    /// Returns whether an edge runs one way only.
    pub(crate) fn is_directed(&self) -> bool {
        self.network.is_directed()
    }

    /// Returns the graph, for searches along its arcs.
    pub(crate) fn graph(&self) -> flow::Network<'a> {
        self.network
    }
}

/// Confirms the rule of the [module documentation](self#range) for a [`Network`]: 4T'
/// must be finite.
fn confirm_network_range<C: Cost + Copy>(network: flow::Network<'_>, capacities: &[C]) -> Result<(), CutError> {
    let infinite_edges = zip(network.edges(), capacities)
        .filter(|&(&[first, second], capacity)| first != second && capacity.is_infinite())
        .count();
    if let Some(component_total) = flow::component_total(network.edges(), capacities) {
        let component_search_total = component_total.saturating_mul(1 + 2 * infinite_edges as u128);
        if component_search_total.saturating_mul(4) >= i64::MAX as u128 {
            return Err(CutError::Overflow);
        }
    }
    let total = flow::finite_total(network, capacities);
    let stand_in = total.plus(total);
    let search_total = (0..infinite_edges).fold(total, |sum, _| sum.plus(stand_in));
    let doubled = search_total.plus(search_total);
    if doubled.plus(doubled).is_infinite() {
        return Err(CutError::Overflow);
    }
    Ok(())
}

fn confirm_weights<C: Cost + Copy>(edges: &[[NodeId; 2]], weights: &[C]) -> Result<(), CutError> {
    if weights.len() != edges.len() {
        return Err(CutError::WeightCount {
            expected: edges.len() as u32,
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

/// Confirms the rule of the [module documentation](self#range) for an [`Instance`].
fn confirm_range<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<(), CutError> {
    if !crate::flow::components_fit(graph.edges(), weights, 2) {
        return Err(CutError::Overflow);
    }
    let total = zip(graph.edges(), weights)
        .filter(|&(&[first, second], weight)| first != second && !weight.is_infinite())
        .fold(C::ZERO, |sum, (_, &weight)| sum.plus(weight));
    if total.plus(total).is_infinite() {
        return Err(CutError::Overflow);
    }
    Ok(())
}

/// The reason a graph and its weights, or a network, were refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutError {
    /// There is not exactly one weight, or capacity, per edge.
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
