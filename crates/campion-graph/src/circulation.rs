//! Feasible circulations and b-flows: a flow on a [`Digraph`] that keeps every edge
//! between its lower and upper bound and leaves each node with its supply.
//!
//! An [`Instance`] holds the digraph, a supply per node and the two bounds per edge, and
//! [`solve`] returns a [`CirculationOutcome`]: a feasible flow, or a barrier, a set of
//! nodes that proves that none exists. Each one can be checked against the instance
//! alone:
//!
//! ```
//! use campion_graph::circulation::{CirculationOutcome, Instance, solve};
//! use campion_graph::{Digraph, NodeId};
//!
//! // Node 0 sends 3 to node 2, along an arc that takes 2 at most and one through node 1
//! // that must carry at least 1.
//! let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
//! let instance = Instance::new(graph.clone(), vec![3, 0, -3], vec![0, 1, 1], vec![2, 5, 5])?;
//! let CirculationOutcome::Feasible { flows } = solve(&instance) else {
//!     panic!("2 on the direct arc and 1 through node 1 meet every bound");
//! };
//! assert_eq!(instance.check_flow(&flows), Ok(()));
//!
//! // If the path through node 1 takes 0 at most, node 2 cannot receive 3.
//! let instance = Instance::new(graph, vec![3, 0, -3], vec![0, 0, 0], vec![2, 0, 5])?;
//! let CirculationOutcome::Infeasible { barrier } = solve(&instance) else {
//!     panic!("only 2 can reach node 2");
//! };
//! assert_eq!(instance.check_barrier(&barrier), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! A positive supply is what a node sends and a negative one what it demands, so a flow
//! meets the supplies when each node's outflow minus its inflow is its supply. With every
//! supply zero this is a circulation. The supplies must sum to zero. An upper bound of
//! `i64::MAX` is infinite, as infinity is `i64::MAX` in [`Cost`]. Parallel edges stay
//! distinct, and a self-loop carries any flow within its bounds without changing the
//! balance of its node, so the solver gives it its lower bound.
//!
//! This solve runs to completion, so it takes no limits. Permuting the edges can change
//! which flow or barrier it returns, but never whether a flow exists.
//!
//! [`CirculationWorkspace`] solves one instance again and again as its upper bounds fall
//! and rise, starting each solve from the previous flow, and reports which edges no
//! feasible flow can move off their bound, as [its section](self#re-solving) describes.
//!
//! # The algorithm
//!
//! One maximum flow, as LEMON's `Circulation` decides the same question. Each edge first
//! carries its lower bound, which leaves it room for its upper bound minus its lower
//! bound, and leaves each node an excess: its supply, minus the lower bounds of the edges
//! leaving it, plus those of the edges entering it. A super source sends each node with
//! a positive excess that much, and each node with a negative excess sends that much on
//! to a super sink. A flow that saturates every arc out of the super source, added to the
//! lower bounds, meets every bound and every supply, and [`flow::FlowWorkspace`] finds
//! a maximum one by Dinitz's algorithm in O(n²m) time.
//!
//! When the maximum flow falls short, the minimum cut closest to the super source is
//! smaller than the total positive excess. The nodes outside it are the barrier: by the
//! cut's value, their requirement exceeds what the edges entering them can bring in, as
//! the next section defines.
//!
//! - A. J. Hoffman, Some recent applications of the theory of linear inequalities to
//!   extremal combinatorial analysis, Proceedings of Symposia in Applied Mathematics 10,
//!   1960.
//! - LEMON's `Circulation` class template, <https://lemon.cs.elte.hu>.
//!
//! # Checking
//!
//! [`Instance::check_flow`] confirms that a flow keeps each edge within its bounds and
//! that each node's outflow minus its inflow is its supply.
//!
//! [`Instance::check_barrier`] confirms a barrier X by Hoffman's condition. The
//! requirement of X is the net inflow it needs, the negative of its total supply. A flow
//! brings into X at most the upper bounds of the edges entering it, and takes out at
//! least the lower bounds of the edges leaving it, so if the requirement exceeds that
//! capacity, no flow meets the supplies. An infinite edge entering X means that it is no
//! barrier. Hoffman's theorem says that a barrier exists whenever no flow does. Both
//! checks read the instance alone and share nothing with the solve.
//!
//! # Re-solving
//!
//! A [`CirculationWorkspace`] owns an instance and keeps its last flow. Each
//! [`solve`](CirculationWorkspace::solve) takes new upper bounds, lowers every flow above
//! its new upper bound to it, which leaves a surplus at one end of each such edge and a
//! deficit at the other, and repairs that with one maximum flow on a network built once:
//! each edge has a forward copy with room for its upper bound minus its flow and a
//! reversed copy with room for its flow minus its lower bound, and a super source and a
//! super sink connect to the nodes as above. A flow that saturates the super source,
//! added to the lowered flows, meets every bound and every supply. Every capacity comes
//! from the flows and the current bounds on each solve, so a bound that rises again after
//! a rollback leaves no stale residual.
//!
//! When the repair falls short, the nodes outside the minimum cut closest to the super
//! source are a barrier for the current bounds. With X those nodes, the cut's value is
//! the surplus inside X, plus the deficit outside it, plus the room up to the upper
//! bound of each edge entering X, plus the room down to the lower bound of each edge
//! leaving X. That value is below the total surplus, and the flow terms cancel, which
//! leaves the requirement of X above the upper bounds of the edges entering it minus the
//! lower bounds of those leaving it: Hoffman's condition, which
//! [`Instance::check_barrier`] confirms on [`CirculationWorkspace::instance`]. A cut of
//! finite value has no infinite edge entering X.
//!
//! The capacities of a repair can break the [range](self#range) rule of the maximum flow
//! even when the instance meets its own, because flows on edges with no upper bound can
//! grow from one repair to the next and a clamp leaves imbalances measured against
//! earlier bounds. A solve that would break it starts again from the lower bounds, which
//! is a solve from scratch.
//!
//! After a feasible solve, the residual graph of the flow has an arc along each edge
//! below its upper bound and against each edge above its lower bound.
//! [`CirculationWorkspace::residual_labels`] numbers its strongly connected components.
//! For an edge whose lower bound is below its upper bound and whose flow sits at one of
//! them, the residual graph holds only one direction of the edge, so some feasible flow
//! moves it off the bound exactly when the edge's two ends share a component, as
//! [`CirculationWorkspace::can_leave_bound`] reports. A global cardinality constraint's
//! variable-value arcs, bounded by 0 and 1, are always such edges.
//!
//! The components decide nothing for an edge whose flow lies strictly between its bounds.
//! With zero supplies, an edge from u to v bounded by 0 and 2 and an edge from v to u
//! bounded by 1 and 1 fix both flows at 1, yet the residual graph runs both ways between u
//! and v. So such an edge, and an edge with equal bounds, gets `None`.
//!
//! For an edge whose flow cannot leave its bound,
//! [`CirculationWorkspace::separating_set`] gives the nodes that its tail reaches at the
//! upper bound, or its head at the lower bound, in the residual graph. The set holds that
//! end and not the other, and no residual arc leaves it, which is what an explanation of
//! the fixed edge needs.
//!
//! Clamping, setting the capacities, the closest cut and the components add O(n + m) to
//! every solve. [`CirculationWorkspace::augmentations`] and
//! [`CirculationWorkspace::scanned_arcs`] count the maximum flow's own work, which a
//! repair saves. On a global cardinality constraint of 30 variables with 6 values each
//! out of 10, closing the arc in use of each of 20 variables in turn took 20
//! augmentations and 21,168 arc scans in all, against 600 and 49,409 for solves from
//! scratch of the same bounds. A repair moves the one unit that lost its arc, but its
//! layerings still search much of the network.
//!
//! - J.-C. Régin, Generalized arc consistency for global cardinality constraint, AAAI
//!   1996, which repairs the previous flow after values are removed.
//! - N. Downing, T. Feydy and P. J. Stuckey, Explaining flow-based propagation, CPAIOR
//!   2012, <https://doi.org/10.1007/978-3-642-29828-8_10>.
//!
//! # Range
//!
//! Sums never saturate, so entry refuses an instance whose sums could reach the end of
//! the range, as [`CirculationError::Overflow`]. With T the magnitudes of the supplies,
//! plus twice the lower bounds, plus the finite upper bounds, 4T must stay below
//! `i64::MAX`. That covers the maximum flow's own [range](flow#range), because the
//! capacities it solves on total at most T, and every sum of the solve and the checks.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::builder::MAX_EDGES;
use crate::flow::{self, FlowStatus, FlowWorkspace};
use crate::{Digraph, EdgeId, NodeId};

mod check;
mod workspace;

pub use check::Violation;
pub use workspace::{CirculationStatus, CirculationWorkspace};

/// A digraph with a supply per node and a lower and an upper bound per edge, validated as
/// the [module documentation](self) describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    graph: Digraph,
    supplies: Vec<i64>,
    lower_bounds: Vec<i64>,
    upper_bounds: Vec<i64>,
}

/// What [`solve`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CirculationOutcome {
    /// A flow per edge, indexed by [`EdgeId`], that meets every bound and every supply.
    Feasible { flows: Vec<i64> },
    /// The nodes of a barrier, in ascending order, which
    /// [`Instance::check_barrier`] confirms.
    Infeasible { barrier: Vec<NodeId> },
}

/// Finds a flow of `instance` that meets every bound and every supply, or a barrier that
/// proves that none exists, by the [algorithm](self#the-algorithm) of the module.
pub fn solve(instance: &Instance) -> CirculationOutcome {
    let reduction = Reduction::new(instance);
    let flow_instance = flow::Instance::directed(
        &reduction.graph,
        &reduction.capacities,
        reduction.source,
        reduction.sink,
    )
    .expect("the range check on entry covers the reduced network, and its terminals differ");
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(&flow_instance);
    assert_eq!(
        status,
        FlowStatus::Optimal,
        "every arc at a terminal of the reduced network is finite"
    );

    let node_count = instance.graph.node_count() as usize;
    if workspace.value() < reduction.required {
        let outside_cut = |index: &usize| !workspace.closest_to_source()[*index];
        let barrier = (0..node_count)
            .filter(outside_cut)
            .map(|index| NodeId::new(index as u32));
        return CirculationOutcome::Infeasible {
            barrier: barrier.collect(),
        };
    }
    let extra_flows = &workspace.flows()[..instance.lower_bounds.len()];
    let flows = zip(&instance.lower_bounds, extra_flows)
        .map(|(lower, extra)| lower + extra)
        .collect();
    CirculationOutcome::Feasible { flows }
}

/// The maximum flow problem that decides an instance: its edges first, each with room for
/// its upper bound minus its lower bound, then an arc from the super source to each node
/// of positive excess and one from each node of negative excess to the super sink.
struct Reduction {
    graph: Digraph,
    capacities: Vec<i64>,
    source: NodeId,
    sink: NodeId,
    /// The total positive excess, which a feasible instance's maximum flow reaches.
    required: i64,
}

impl Reduction {
    fn new(instance: &Instance) -> Self {
        let node_count = instance.graph.node_count();
        let source = NodeId::new(node_count);
        let sink = NodeId::new(node_count + 1);
        let mut ends = instance.graph.edges().to_vec();
        let mut capacities: Vec<i64> = zip(&instance.lower_bounds, &instance.upper_bounds)
            .map(|(&lower, &upper)| if upper.is_infinite() { upper } else { upper - lower })
            .collect();
        let mut required = 0;
        for (index, excess) in instance.excesses().into_iter().enumerate() {
            let node = NodeId::new(index as u32);
            match excess.cmp(&0) {
                Ordering::Greater => {
                    ends.push([source, node]);
                    required += excess;
                }
                Ordering::Less => ends.push([node, sink]),
                Ordering::Equal => continue,
            }
            capacities.push(excess.abs());
        }
        Self {
            graph: Digraph::from_ends(node_count + 2, ends),
            capacities,
            source,
            sink,
            required,
        }
    }
}

impl Instance {
    /// Checks that there is a supply per node of `graph` and a lower and an upper bound
    /// per edge, that each lower bound is finite, not negative and at most its upper
    /// bound, that the totals are in the [range](self#range), and that the supplies sum
    /// to zero.
    pub fn new(
        graph: Digraph,
        supplies: Vec<i64>,
        lower_bounds: Vec<i64>,
        upper_bounds: Vec<i64>,
    ) -> Result<Self, CirculationError> {
        let instance = Self {
            graph,
            supplies,
            lower_bounds,
            upper_bounds,
        };
        instance.confirm_counts()?;
        confirm_bounds(&instance.lower_bounds, &instance.upper_bounds)?;
        confirm_range(&instance.supplies, &instance.lower_bounds, &instance.upper_bounds)?;
        let total: i64 = instance.supplies.iter().sum();
        if total != 0 {
            return Err(CirculationError::Unbalanced { total });
        }
        Ok(instance)
    }

    pub fn graph(&self) -> &Digraph {
        &self.graph
    }

    /// Returns the supply of every node, indexed by [`NodeId`].
    pub fn supplies(&self) -> &[i64] {
        &self.supplies
    }

    /// Returns the lower bound of every edge, indexed by [`EdgeId`].
    pub fn lower_bounds(&self) -> &[i64] {
        &self.lower_bounds
    }

    /// Returns the upper bound of every edge, indexed by [`EdgeId`], where `i64::MAX` is
    /// infinite.
    pub fn upper_bounds(&self) -> &[i64] {
        &self.upper_bounds
    }

    /// Returns what each node must still send once every edge carries its lower bound:
    /// its supply, minus the lower bounds leaving it, plus those entering it.
    fn excesses(&self) -> Vec<i64> {
        let mut excesses = self.supplies.clone();
        for (&[tail, head], &lower) in zip(self.graph.edges(), &self.lower_bounds) {
            excesses[tail.index()] -= lower;
            excesses[head.index()] += lower;
        }
        excesses
    }

    fn confirm_counts(&self) -> Result<(), CirculationError> {
        let nodes = self.graph.node_count();
        let edges = self.graph.edge_count();
        if self.supplies.len() != nodes as usize {
            let supplies = self.supplies.len();
            return Err(CirculationError::SupplyCount { nodes, supplies });
        }
        for bounds in [&self.lower_bounds, &self.upper_bounds] {
            if bounds.len() != edges as usize {
                let bounds = bounds.len();
                return Err(CirculationError::BoundCount { edges, bounds });
            }
        }
        // The reduction adds two nodes and at most an arc per node.
        if nodes > u32::MAX - 2 || edges as usize + nodes as usize > MAX_EDGES {
            return Err(CirculationError::TooLarge);
        }
        Ok(())
    }

    /// Replaces the upper bounds with `upper_bounds` if they pass the checks of
    /// [`new`](Self::new) against the supplies and lower bounds, and otherwise leaves the
    /// instance as it was.
    fn replace_upper_bounds(&mut self, upper_bounds: &[i64]) -> Result<(), CirculationError> {
        if upper_bounds.len() != self.upper_bounds.len() {
            let edges = self.graph.edge_count();
            let bounds = upper_bounds.len();
            return Err(CirculationError::BoundCount { edges, bounds });
        }
        confirm_bounds(&self.lower_bounds, upper_bounds)?;
        confirm_range(&self.supplies, &self.lower_bounds, upper_bounds)?;
        self.upper_bounds.copy_from_slice(upper_bounds);
        Ok(())
    }
}

fn confirm_bounds(lower_bounds: &[i64], upper_bounds: &[i64]) -> Result<(), CirculationError> {
    let is_refused = |(&lower, &upper): (&i64, &i64)| lower < 0 || lower.is_infinite() || lower > upper;
    match zip(lower_bounds, upper_bounds).position(is_refused) {
        Some(position) => Err(CirculationError::InvalidBounds {
            edge: EdgeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

/// Confirms the rule of the [module documentation](self#range).
fn confirm_range(supplies: &[i64], lower_bounds: &[i64], upper_bounds: &[i64]) -> Result<(), CirculationError> {
    let supplies = supplies.iter().map(|supply| supply.checked_abs());
    let lower_bounds = lower_bounds.iter().map(|lower| lower.checked_mul(2));
    let upper_bounds = upper_bounds
        .iter()
        .filter(|upper| !upper.is_infinite())
        .copied()
        .map(Some);
    let total = supplies
        .chain(lower_bounds)
        .chain(upper_bounds)
        .try_fold(0_i64, |sum, term| sum.checked_add(term?));
    match total.and_then(|total| total.checked_mul(4)) {
        Some(quadrupled) if !quadrupled.is_infinite() => Ok(()),
        _ => Err(CirculationError::Overflow),
    }
}

/// The reason an instance was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CirculationError {
    /// There is not exactly one supply per node.
    SupplyCount { nodes: u32, supplies: usize },
    /// There is not exactly one lower bound, or one upper bound, per edge.
    BoundCount { edges: u32, bounds: usize },
    /// The graph is too large to add the super source, the super sink and an arc per node,
    /// or, for a [`CirculationWorkspace`], a reversed copy of each edge and two arcs per
    /// node.
    TooLarge,
    /// This edge's lower bound is negative, infinite or above its upper bound.
    InvalidBounds { edge: EdgeId },
    /// The totals are past the range the [module documentation](self#range) gives.
    Overflow,
    /// The supplies sum to `total` rather than zero.
    Unbalanced { total: i64 },
}

impl Display for CirculationError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::SupplyCount { nodes, supplies } => {
                write!(formatter, "{supplies} supplies do not match {nodes} nodes")
            }
            Self::BoundCount { edges, bounds } => write!(formatter, "{bounds} bounds do not match {edges} edges"),
            Self::TooLarge => write!(formatter, "the graph is too large for the reduction to a maximum flow"),
            Self::InvalidBounds { edge } => write!(
                formatter,
                "the lower bound of edge {} is negative, infinite or above its upper bound",
                edge.index()
            ),
            Self::Overflow => write!(formatter, "the supplies and bounds could overflow"),
            Self::Unbalanced { total } => write!(formatter, "the supplies sum to {total}, not zero"),
        }
    }
}

impl Error for CirculationError {}
