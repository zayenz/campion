//! Maximum flows and minimum s-t cuts.
//!
//! A flow sends as much as it can from a source node to a sink node, keeping every
//! edge within its capacity and every other node in balance. An s-t cut is a set of
//! nodes that holds the source and not the sink, and its value is the total capacity
//! of the edges that cross it. The largest flow and the smallest cut have the same
//! value, and one solve finds both.
//!
//! [`Instance`] takes a [`Digraph`] or a [`Graph`], a capacity per [`EdgeId`], and the
//! two terminals. [`maximum_flow`] is the one-line solve by Dinic's algorithm, and
//! [`FlowWorkspace`] is the same solve for a caller that repeats it, because the
//! workspace keeps its buffers between calls. [`push_relabel`] and
//! [`PushRelabelWorkspace`] solve the same problem by push-relabel, with the same
//! results apart from the flows. Any [`Cost`] type serves.
//!
//! - A directed edge carries flow from its first end to its second.
//! - An undirected edge carries flow either way, up to its capacity, so its flow may
//!   be negative. A negative flow runs from its second end to its first.
//! - A self-loop is inert. It carries no flow and never crosses a cut, whatever its
//!   capacity.
//! - Parallel edges stay distinct, each with its own flow.
//! - A capacity of zero hides an edge, so a solve needs no [`View`](crate::View).
//! - An infinite capacity means an edge that may not be cut. If every s-t cut holds
//!   such an edge, the outcome is [`FlowOutcome::Infeasible`], which is exactly when a
//!   path of infinite arcs runs from the source to the sink. On a [`Digraph`] only
//!   forward arcs count.
//! - With no path from the source to the sink, the value and every flow are zero.
//! - A source equal to the sink is [`FlowError::SameTerminals`], and a terminal outside
//!   the graph is [`FlowError::UnknownNode`], so a graph of no nodes always gives that.
//!
//! The result is a function of the input, so a repeated call returns the same result.
//! Permuting the edges can change the flows and which cuts tie. With `i64` the value
//! stays the same. With `f64` it can differ by rounding, as [its section](self#f64) says.
//! On `i64` the two algorithms give the same value, the same closest cuts and the same
//! [`is_cut_unique`](MaximumFlow::is_cut_unique), and only their flows and
//! [`phases`](MaximumFlow::phases) can differ.
//!
//! These solves run to completion, so they take no limits.
//!
//! # Minimum cuts
//!
//! The minimum cuts of a network are closed under union and intersection, so one of
//! them lies inside all the others and one contains them all. A result names both:
//!
//! - The cut closest to the source is the set of nodes the source reaches along arcs
//!   with residual capacity.
//! - The cut closest to the sink is the complement of the nodes that reach the sink
//!   along such arcs.
//!
//! Uniqueness is defined on sets of nodes: the minimum cut is unique when exactly one
//! set of nodes attains the minimum, which is when these two sets are equal. An
//! isolated node therefore makes the cut not unique, because it can lie on either side
//! while the same edges cross.
//!
//! # The algorithms
//!
//! Residuals are indexed by [`ArcId`], and `a.rev()` is the reverse of arc `a`. A
//! directed edge starts at its capacity and 0, and an undirected one at its capacity on
//! both arcs. Flows are kept per edge rather than read from the residuals, because the
//! residuals of an undirected infinite edge stay infinite and say nothing of its flow.
//!
//! ## Dinic
//!
//! Dinitz's algorithm. Each phase labels the nodes with their distance from the source
//! along arcs with residual capacity, then pushes a blocking flow along arcs that climb
//! one level. A search resumes at the arc each node last tried and backs up only as far
//! as the first saturated arc, so no step recurses. This takes O(n²m) time for n nodes
//! and m edges, and O(min(n^(2/3), √m) m) on unit capacities. Deciding infeasibility
//! and finding the cuts add O(n + m).
//!
//! Before the first phase, one search along infinite arcs decides infeasibility, so a
//! stand-in for infinity never enters a sum.
//!
//! - Y. Dinitz, Algorithm for solution of a problem of maximum flow in networks with
//!   power estimation, Soviet Mathematics Doklady 11, 1970.
//! - Y. Dinitz, Dinitz' algorithm: the original version and Even's version, in
//!   Theoretical Computer Science: Essays in Memory of Shimon Even, LNCS 3895, 2006.
//!
//! ## Push-relabel
//!
//! Goldberg and Tarjan's method, built as Cherkassky and Goldberg's hi_pr is. Each node
//! has a label, a lower bound on its distance to the sink along open arcs, and a node
//! with excess pushes it along open arcs to nodes one label lower, or else raises its
//! label to one more than the lowest it has an open arc to. A node at the top label,
//! the node count, takes no part. [`Selection`] chooses the next node with excess: the
//! highest label, as hi_pr does, in O(n²√m) time, or first in, first out, in O(n³).
//!
//! - **Gap heuristic.** When a relabelling leaves no node at some label, no node above it
//!   reaches the sink, so all of them move to the top.
//! - **Global relabelling.** A breadth-first search from the sink along open arcs sets
//!   every label to the exact distance. It starts the first phase and recurs once the
//!   work of the relabellings since the last one, 12 per relabelling plus the arcs it
//!   scans, passes 12n + 2m, hi_pr's frequency. [`phases`](MaximumFlow::phases) counts
//!   these searches.
//! - **Two phases.** The first builds a preflow: it ends when no node below the top has
//!   excess, and the excess at the sink is then the value of a minimum cut. The second
//!   returns the excess left elsewhere to the source by first in, first out push and
//!   relabel along arcs that only cancel flow, which makes the preflow a flow.
//!
//! Infinite capacities need a stand-in, because excess must be finite. A search from the
//! source along infinite arcs comes first. If it reaches the sink, the outcome is
//! infeasible. Otherwise the nodes it reaches, the source set, lie on the source side of
//! every cut with no infinite edge, so they act as one source: they stay at the top, and
//! the first phase starts by saturating the finite arcs that leave them. Every other
//! infinite capacity counts as 2T during both phases, where T is the total of the
//! [range](self#range), which is more than any finite cut. Last, each node of the
//! source set receives its deficit along the infinite arc by which the search reached
//! it, and the closest cuts come from the residuals of the true capacities.
//!
//! - A. V. Goldberg and R. E. Tarjan, A new approach to the maximum-flow problem, Journal
//!   of the ACM 35(4), 1988.
//! - B. V. Cherkassky and A. V. Goldberg, On implementing the push-relabel method for the
//!   maximum flow problem, Algorithmica 19, 1997.
//! - The comparison of arXiv 1507.01926, which found hi_pr clearly ahead on DIMACS
//!   instances.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses capacities that could reach the end of
//! the range, as [`FlowError::Overflow`], even when the flow would fit. With T the total
//! of the finite capacities of edges that are not self-loops, 4T must stay finite. So
//! the largest `i64` total accepted is 2⁶¹ − 1. Infinite capacities and self-loops do
//! not count towards T.
//!
//! For a lexicographic cost the rule also bounds each component on its own, because
//! [`Cost::plus`] saturates only the leading one and a small leading component can hide
//! a large trailing one. With T taken as the sum of the largest absolute component of
//! each finite capacity of an edge that is not a self-loop, 4T must stay below
//! `i64::MAX`, or the outcome is [`FlowError::Overflow`].
//!
//! This covers the arithmetic of a solve:
//!
//! - After the search along infinite arcs a cut with no infinite edge exists, so the
//!   flow value F is at most T.
//! - Each augmentation raises F by its amount and moves any edge's flow by at most that
//!   amount, so the magnitude of a flow is at most F. At any node the gross inflow and
//!   the gross outflow are each at most F.
//! - A finite residual is at most 2c on an undirected edge of capacity c. On a directed
//!   one it is at most c, or at most F on the reverse of an infinite edge. So every
//!   finite residual is at most 2T.
//! - A cut's value and the checker's sums on a solver's flow are at most T.
//!
//! So only an arc of infinite capacity holds an infinite residual. The search along
//! infinite arcs rules out a path of nothing else, so an augmentation's amount is
//! finite.
//!
//! Push-relabel stays in the same range:
//!
//! - The saturated arcs out of the source set create an excess of at most T in all, and
//!   pushes only move it, so every excess is at most T in magnitude.
//! - With an infinite capacity counting as 2T, a flow is at most 2T in magnitude, and a
//!   residual at most twice that, 4T, on an undirected edge with an infinite capacity.
//! - The second phase only shrinks flows, and routing through the source set adds at
//!   most the flow's value, at most T, along arcs that are infinite anyway.
//!
//! That needs 2T to be finite. The second doubling is a margin for `f64`, whose sums
//! depend on their order: the check sums in id order and the search in another, and
//! with fewer than 2³² terms rounding moves a sum by far less than a factor of two. Both
//! cost types share the one rule.
//!
//! # `f64`
//!
//! The search uses no tolerance, and it terminates. The arc that limits a path reaches
//! exact zero, because x − x = 0. A positive residual never rounds to zero, because
//! a − b ≠ 0 when a ≠ b, and the phases depend only on which residuals are positive.
//!
//! Push-relabel terminates for the same reasons. A push moves the smaller of an excess
//! and a residual, and whichever set the amount reaches exact zero, while the other
//! stays positive. In the second phase rounding can leave excess at a node that no arc
//! can cancel back towards the source. Such a node reaches the top label and keeps its
//! excess, which is dropped from the flow rather than relabelled without end.
//!
//! Rounding can leave a flow that breaks conservation or a capacity by a little, and a
//! flow and a cut whose values differ. The closest cuts and
//! [`is_cut_unique`](MaximumFlow::is_cut_unique) follow exact zeros of the residuals, so
//! rounding can change them too.
//!
//! The checks compare exactly, so on `f64` they are advisory: they can refuse a good
//! result and accept a bad one. They are a proof only when the capacities, the flows
//! and their sums are integers below 2⁵³. Integer capacities with 2T below 2⁵³ keep the
//! search itself exact.
//!
//! # Checking
//!
//! [`Instance`] reads the raw input and shares nothing with the search. Its
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation confirms that a
//! claim is a feasible flow of the claimed value, and it does **not** prove the flow
//! maximum. [`Instance::check_cut`] does prove that, given a cut of a result, on `i64`
//! and on `f64` as [the section above](self#f64) says.
//!
//! The proof is weak duality. The net flow across any cut equals the flow's value, and
//! it is at most the cut's capacity, because each crossing edge carries at most its
//! capacity. So every flow is worth at most every cut, and a feasible flow and a cut of
//! equal value are both optimal.
//!
//! [`Instance::check_path`] proves an infeasible outcome, under the same condition for
//! `f64`: every cut must cross a path from the source to the sink, and every arc of
//! the path is infinite.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::{ArcId, Digraph, EdgeId, Graph, NodeId};

pub(crate) mod buckets;
mod check;
mod cuts;
mod dinic;
mod push_relabel;

pub use check::Violation;
pub use dinic::FlowWorkspace;
pub use push_relabel::{PushRelabelWorkspace, Selection, push_relabel};

/// A maximum flow, with the minimum cuts that certify it. The
/// [module documentation](self#f64) says when that is a proof.
#[derive(Debug, Clone, PartialEq)]
pub struct MaximumFlow<C> {
    /// Per edge, the net flow along its forward arc. On a [`Graph`] it may be negative,
    /// which means the flow runs from the edge's second end to its first.
    pub flows: Vec<C>,
    /// The net flow out of the source, summed in ascending edge id order.
    pub value: C,
    /// Per node, whether it is on the source side of the minimum cut closest to the
    /// source.
    pub closest_to_source: Vec<bool>,
    /// Per node, whether it is on the source side of the minimum cut closest to the
    /// sink.
    pub closest_to_sink: Vec<bool>,
    /// Whether exactly one set of nodes gives a minimum cut, as the
    /// [module documentation](self#minimum-cuts) defines it.
    pub is_cut_unique: bool,
    /// How many phases the search ran: the blocking flows of Dinic's algorithm, or the
    /// global relabellings of push-relabel.
    pub phases: u32,
}

/// How a solve of a [`FlowWorkspace`] or a [`PushRelabelWorkspace`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowStatus {
    /// The workspace holds a maximum flow and its minimum cuts.
    Optimal,
    /// Every s-t cut holds an infinite edge, and the workspace holds a path of infinite
    /// arcs.
    Infeasible,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum FlowOutcome<C> {
    /// A maximum flow.
    Optimal(MaximumFlow<C>),
    /// Every s-t cut holds an infinite edge. `path` runs from the source to the sink
    /// along arcs of infinite capacity, and is a shortest such path.
    Infeasible { path: Vec<ArcId> },
}

/// Finds a maximum flow and the minimum cuts of `instance`, as the
/// [module documentation](self) describes.
///
/// ```
/// use campion_core::{Solution, SolutionChecker};
/// use campion_graph::flow::{FlowOutcome, Instance, maximum_flow};
/// use campion_graph::{Digraph, NodeId};
///
/// // Two paths from node 0 to node 3, and an arc from one to the other.
/// let graph = Digraph::from_edges(4, &[0, 0, 1, 1, 2], &[1, 2, 2, 3, 3])?;
/// let capacities = [3_i64, 2, 1, 2, 3];
/// let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(3))?;
///
/// let FlowOutcome::Optimal(found) = maximum_flow(&instance) else {
///     panic!("every capacity is finite");
/// };
/// assert_eq!(found.value, 5);
/// assert_eq!(found.flows, [3, 2, 1, 2, 3]);
///
/// // A cut as large as the flow proves both optimal.
/// assert_eq!(found.closest_to_source, [true, false, false, false]);
/// assert_eq!(found.closest_to_sink, [true, true, true, false]);
/// assert!(!found.is_cut_unique);
/// assert_eq!(instance.check_cut(&found.flows, &found.closest_to_source), Ok(()));
///
/// let claimed = Solution::new(found.flows, found.value).unwrap();
/// assert_eq!(instance.check(&claimed), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_flow<C: Cost + Copy>(instance: &Instance<'_, C>) -> FlowOutcome<C> {
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(instance);
    workspace.into_outcome(status)
}

/// A network with validated capacities and terminals, which is what a solve takes and
/// what a claimed flow or cut is checked against.
///
/// It borrows the graph and the capacities, so one graph can serve many capacities and
/// many pairs of terminals. Building one allocates nothing. The adapter in `runner`
/// uses the file's owned `FlowNetwork`, because a runner instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    network: Network<'a>,
    capacities: &'a [C],
    source: NodeId,
    sink: NodeId,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Checks that `capacities` holds one valid capacity per edge of `graph`, all of them
    /// in the range the [module documentation](self#range) gives, and that `source` and
    /// `sink` are two different nodes of it.
    pub fn directed(graph: &'a Digraph, capacities: &'a [C], source: NodeId, sink: NodeId) -> Result<Self, FlowError> {
        Self::new(Network::Directed(graph), capacities, source, sink)
    }

    /// Checks an undirected network, as [`directed`](Self::directed) does.
    pub fn undirected(graph: &'a Graph, capacities: &'a [C], source: NodeId, sink: NodeId) -> Result<Self, FlowError> {
        Self::new(Network::Undirected(graph), capacities, source, sink)
    }

    pub(crate) fn new(
        network: Network<'a>,
        capacities: &'a [C],
        source: NodeId,
        sink: NodeId,
    ) -> Result<Self, FlowError> {
        confirm_capacities(network, capacities)?;
        confirm_terminals(network, source, sink)?;
        confirm_range(network, capacities)?;
        Ok(Self {
            network,
            capacities,
            source,
            sink,
        })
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

    pub(crate) fn source(&self) -> NodeId {
        self.source
    }

    pub(crate) fn sink(&self) -> NodeId {
        self.sink
    }

    /// Returns whether an edge carries flow one way only.
    pub(crate) fn is_directed(&self) -> bool {
        self.network.is_directed()
    }
}

/// The graph of an [`Instance`], which is either kind.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Network<'a> {
    Directed(&'a Digraph),
    Undirected(&'a Graph),
}

impl<'a> Network<'a> {
    pub(crate) fn node_count(self) -> u32 {
        match self {
            Self::Directed(graph) => graph.node_count(),
            Self::Undirected(graph) => graph.node_count(),
        }
    }

    pub(crate) fn edges(self) -> &'a [[NodeId; 2]] {
        match self {
            Self::Directed(graph) => graph.edges(),
            Self::Undirected(graph) => graph.edges(),
        }
    }

    pub(crate) fn head(self, arc: ArcId) -> NodeId {
        match self {
            Self::Directed(graph) => graph.head(arc),
            Self::Undirected(graph) => graph.head(arc),
        }
    }

    /// Returns every arc leaving `node`, backward arcs of directed edges included, so
    /// one search serves both kinds.
    pub(crate) fn arcs(self, node: NodeId) -> &'a [ArcId] {
        match self {
            Self::Directed(graph) => graph.all_arcs(node),
            Self::Undirected(graph) => graph.arcs(node),
        }
    }

    /// Returns whether an edge runs one way only.
    pub(crate) fn is_directed(self) -> bool {
        matches!(self, Self::Directed(_))
    }
}

fn confirm_capacities<C: Cost + Copy>(network: Network<'_>, capacities: &[C]) -> Result<(), FlowError> {
    let expected = network.edges().len();
    if capacities.len() != expected {
        return Err(FlowError::CapacityCount {
            expected: expected as u32,
            capacities: capacities.len(),
        });
    }
    let is_refused = |capacity: &C| !capacity.is_valid() || *capacity < C::ZERO;
    match capacities.iter().position(is_refused) {
        Some(position) => Err(FlowError::InvalidCapacity {
            edge: EdgeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

pub(crate) fn confirm_terminals(network: Network<'_>, source: NodeId, sink: NodeId) -> Result<(), FlowError> {
    for node in [source, sink] {
        if node.index() >= network.node_count() as usize {
            return Err(FlowError::UnknownNode { node });
        }
    }
    if source == sink {
        return Err(FlowError::SameTerminals { node: source });
    }
    Ok(())
}

/// Confirms the rule of the [module documentation](self#range).
pub(crate) fn confirm_range<C: Cost + Copy>(network: Network<'_>, capacities: &[C]) -> Result<(), FlowError> {
    if !components_fit(network.edges(), capacities, 4) {
        return Err(FlowError::Overflow);
    }
    let total = finite_total(network, capacities);
    let doubled = total.plus(total);
    if doubled.plus(doubled).is_infinite() {
        return Err(FlowError::Overflow);
    }
    Ok(())
}

/// Returns whether `factor` times T stays below `i64::MAX` for every component of a
/// lexicographic cost, with T the sum over the finite `capacities` of edges that are not
/// self-loops of their largest absolute component. Scalar costs always pass, because
/// their rule sums the costs themselves. A small leading component can hide a large
/// trailing one, and [`Cost::plus`] does not saturate trailing components.
pub(crate) fn components_fit<C: Cost + Copy>(edges: &[[NodeId; 2]], capacities: &[C], factor: u64) -> bool {
    component_total(edges, capacities).is_none_or(|total| total.saturating_mul(u128::from(factor)) < i64::MAX as u128)
}

/// Returns the sum that [`components_fit`] bounds, exactly, or `None` for a scalar
/// cost.
pub(crate) fn component_total<C: Cost + Copy>(edges: &[[NodeId; 2]], capacities: &[C]) -> Option<u128> {
    C::ZERO.components()?;
    let total = zip(edges, capacities)
        .filter(|&(&[first, second], capacity)| first != second && !capacity.is_infinite())
        .map(|(_, &capacity)| u128::from(crate::component_magnitude(capacity)))
        .sum();
    Some(total)
}

/// Returns T of the [module documentation](self#range): the total of the finite
/// capacities of edges that are not self-loops, summed in ascending edge id order.
pub(crate) fn finite_total<C: Cost + Copy>(network: Network<'_>, capacities: &[C]) -> C {
    zip(network.edges(), capacities)
        .filter(|&(&[first, second], capacity)| first != second && !capacity.is_infinite())
        .fold(C::ZERO, |sum, (_, &capacity)| sum.plus(capacity))
}

/// The work that a relabelling counts besides the arcs it scans, hi_pr's `BETA`.
pub(crate) const RELABEL_WORK: usize = 12;

/// Returns how much relabelling work push-relabel allows between global relabellings:
/// hi_pr's 6n + m, with n nodes and m edges, over its frequency of one half.
pub(crate) fn global_relabelling_threshold(network: Network<'_>) -> usize {
    2 * (6 * network.node_count() as usize + network.edges().len())
}

/// Returns whether `arc` has infinite capacity, as an edge's forward arc or either arc of
/// an undirected edge does when the edge's capacity is infinite.
pub(crate) fn is_infinite_arc<C: Cost + Copy>(network: Network<'_>, capacities: &[C], arc: ArcId) -> bool {
    let is_open = arc.is_forward() || !network.is_directed();
    is_open && capacities[arc.edge().index()].is_infinite()
}

/// The reason a network was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowError {
    /// There is not exactly one capacity per edge.
    CapacityCount { expected: u32, capacities: usize },
    /// This edge's capacity is NaN, negative infinity or negative, even on a self-loop.
    InvalidCapacity { edge: EdgeId },
    /// A terminal is not a node of the graph.
    UnknownNode { node: NodeId },
    /// The source and the sink are this one node.
    SameTerminals { node: NodeId },
    /// The capacities are past the range the [module documentation](self#range) gives.
    Overflow,
}

impl Display for FlowError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CapacityCount { expected, capacities } => {
                write!(formatter, "{capacities} capacities do not match {expected} edges")
            }
            Self::InvalidCapacity { edge } => {
                write!(formatter, "the capacity of edge {} is not valid", edge.index())
            }
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::SameTerminals { node } => {
                write!(formatter, "node {} cannot be both source and sink", node.index())
            }
            Self::Overflow => write!(formatter, "the capacities could overflow the cost type"),
        }
    }
}

impl Error for FlowError {}
