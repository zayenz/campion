//! The minimum-cost flow problem: its [`Network`], its range contract and the
//! checks that confirm a result without trusting a solver. A [`NetworkView`] is the
//! same problem over data that the caller owns and changes between solves.
//!
//! A network is a [`Digraph`] with a supply per node and an [`Arc`] per edge. A
//! positive supply is what a node sends and a negative one what it demands. A flow
//! gives each edge an amount within its lower bound and capacity, so that what
//! leaves each node minus what enters it is its supply. Its cost is the sum over
//! edges of flow times cost, and a solver finds a flow of least cost:
//!
//! ```
//! use campion_flow::{Arc, Network, OptimalFlow};
//! use campion_graph::Digraph;
//!
//! // Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose
//! // arcs carry one unit each.
//! let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
//! let arcs = vec![
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 5, cost: 3 },
//! ];
//! let network = Network::new(graph, vec![2, 0, -2], arcs)?;
//!
//! let optimal = OptimalFlow { flows: vec![1, 1, 1], potentials: vec![0, 1, 3] };
//! assert_eq!(network.check_optimal(&optimal), Ok(5));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - A capacity of [`INFINITE_CAPACITY`], which is `i64::MAX` and the infinity of
//!   [`Cost`](campion_core::Cost) on `i64`, puts no upper limit on an edge's flow.
//! - Supplies, lower bounds and capacities are `i64` amounts. Costs are any
//!   [`FlowCost`], which is `i64` or `f64`, and must be finite.
//! - Parallel edges stay distinct, each with its own flow. A self-loop leaves the
//!   balance of its node unchanged, and its flow still counts towards the cost.
//!
//! # Range
//!
//! [`Network::new`] refuses input that could carry a solver's arithmetic past the end
//! of its types, rather than let a sum saturate, as [`NetworkError::AmountRange`] and
//! [`NetworkError::CostRange`].
//!
//! Let B be the sum of the magnitudes of the supplies plus, over the edges, each
//! finite capacity and the lower bound of each infinite one. Then 4B must stay below
//! `i64::MAX`, so the largest B accepted is 2⁶¹ − 1. A solver may remove the lower
//! bounds by a shift: it sends each lower bound l of an edge from its tail to its
//! head up front, so the edge keeps a capacity of c − l, the tail's supply falls by l
//! and the head's rises by l. After the shift every supply and capacity is at most B
//! in magnitude, and the positive supplies total at most B. A basic flow, which
//! successive shortest paths and network simplex keep, then carries at most 2B on
//! any edge, so its flows, excesses and residuals stay within 2B. The second
//! doubling is a margin, as in [`campion_graph::flow`]. A re-solve by successive
//! shortest paths spends it on the flow it carries over, as
//! [its range](crate::ssp#range) describes.
//!
//! Let C be the largest magnitude of a cost, and k be 4n rounded up to a power of two
//! for n nodes. Then kC must stay finite: on `i64` below `i64::MAX`, and on `f64` at
//! most `f64::MAX`. A path or cycle of at most n edges then costs at most nC in
//! magnitude, and the potentials and reduced costs along it stay within kC, as in the
//! range of [`campion_path_search`](https://docs.rs/campion-path-search).
//!
//! The total cost of a flow is not bounded by either rule, because it multiplies
//! amounts by costs. The integer check sums products in checked `i128` and narrows
//! once. It returns [`Violation::CostOverflow`] on accumulator overflow or if the
//! final total is outside the finite `i64` range. Floating-point products and
//! partial sums must each stay finite in edge order.
//!
//! # Certificates
//!
//! Each outcome of a solve has a certificate that a check confirms from the network
//! alone:
//!
//! - [`OptimalFlow`]: a feasible flow and node potentials π that leave every residual
//!   arc with a reduced cost of at least zero. The reduced cost of an edge from u to v
//!   of cost c is c + π(u) − π(v). Its forward arc is residual when the flow is below
//!   the capacity, and its backward arc, of reduced cost −(c + π(u) − π(v)), when the
//!   flow is above the lower bound. With no residual arc of negative reduced cost
//!   there is no negative residual cycle, so the flow is optimal.
//! - [`InfeasibleCut`]: a set S of nodes whose net demand exceeds what can enter it,
//!   −supply(S) > Σ capacity(edges entering S) − Σ lower(edges leaving S), with no
//!   infinite edge entering S. Every flow moves exactly −supply(S) into S net, and at
//!   most the right-hand side, so no flow is feasible. A set can prove infeasibility
//!   through its lower bounds alone, even when every supply is zero.
//! - [`UnboundedCycle`]: a feasible flow and a cycle of negative total cost whose
//!   edges all have infinite capacity. Adding any amount around the cycle keeps the
//!   flow feasible and lowers its cost without limit. The feasible flow is needed: a
//!   negative cycle alone proves nothing when the supplies cannot be met.
//!
//! # `f64`
//!
//! On `i64` every product, sum and reduced cost of a check is exact, so each check is
//! a proof. On `f64`, a check computes flow × cost by converting the flow to `f64`,
//! adds the products in ascending edge id order and a cycle's costs in cycle order,
//! each from zero, and computes a reduced cost as (c + π(u)) − π(v). Each operation
//! rounds, and a result that is not finite is a violation. The checks therefore hold
//! in the arithmetic of `f64` only: rounding can hide a negative reduced cost or make
//! a cycle seem negative. A check is a proof as on `i64` when the costs and potentials
//! are integers and every product and sum it forms is at most 2⁵³ in magnitude.
//! Amounts are `i64` on both, so feasibility and the infeasibility cut are always
//! exact.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, EdgeId};

use crate::FlowCost;

mod check;

pub(crate) use check::confirm_reduced_costs;
pub use check::{FlowOutcome, InfeasibleCut, OptimalFlow, UnboundedCycle, Violation};

/// The capacity of an edge whose flow has no upper limit.
pub const INFINITE_CAPACITY: i64 = i64::MAX;

/// The terms of one edge of a [`Network`]: its flow must lie between `lower` and
/// `capacity`, and each unit of flow costs `cost`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc<C> {
    pub lower: i64,
    /// The largest flow, or [`INFINITE_CAPACITY`] for no limit.
    pub capacity: i64,
    pub cost: C,
}

impl<C> Arc<C> {
    /// Returns whether this edge's flow has no upper limit.
    pub fn is_infinite(&self) -> bool {
        self.capacity == INFINITE_CAPACITY
    }
}

/// A validated minimum-cost flow problem, as [the module](self) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct Network<C> {
    graph: Digraph,
    supplies: Vec<i64>,
    arcs: Vec<Arc<C>>,
}

impl<C: FlowCost> Network<C> {
    /// Builds a network from `graph`, a supply per node, indexed by
    /// [`NodeId`](campion_graph::NodeId), and an arc per edge, indexed by [`EdgeId`].
    ///
    /// It checks, in this order, that there is a supply per node and an arc per edge,
    /// that each arc has a lower bound of at least zero and at most its capacity and a
    /// finite cost, that the supplies sum to zero, and that the input is within the
    /// [range](self#range).
    pub fn new(graph: Digraph, supplies: Vec<i64>, arcs: Vec<Arc<C>>) -> Result<Self, NetworkError> {
        confirm_counts(&graph, supplies.len(), &[arcs.len()])?;
        let network = Self { graph, supplies, arcs };
        confirm_terms(&network)?;
        Ok(network)
    }
}

impl<C> Network<C> {
    pub fn graph(&self) -> &Digraph {
        &self.graph
    }

    /// Returns each node's supply, indexed by [`NodeId`](campion_graph::NodeId).
    pub fn supplies(&self) -> &[i64] {
        &self.supplies
    }

    /// Returns each edge's arc, indexed by [`EdgeId`].
    pub fn arcs(&self) -> &[Arc<C>] {
        &self.arcs
    }
}

/// A validated minimum-cost flow problem over data that the caller owns: a graph, a
/// supply per node, and a column per edge of lower bounds, capacities and costs.
///
/// It is what [`Network`] is, but borrowed, for a caller that changes its columns in
/// place and solves again with
/// [`SspWorkspace::reoptimise`](crate::ssp::SspWorkspace::reoptimise). Building one
/// allocates nothing.
#[derive(Debug, Clone, Copy)]
pub struct NetworkView<'a, C> {
    graph: &'a Digraph,
    supplies: &'a [i64],
    lower_bounds: &'a [i64],
    capacities: &'a [i64],
    costs: &'a [C],
}

impl<'a, C: FlowCost> NetworkView<'a, C> {
    /// Builds a view of `graph`, a supply per node, indexed by
    /// [`NodeId`](campion_graph::NodeId), and a lower bound, a capacity and a cost per
    /// edge, indexed by [`EdgeId`].
    ///
    /// It makes the checks of [`Network::new`] in the same order, and refuses the first
    /// column without an entry per edge as [`NetworkError::ArcCount`].
    pub fn new(
        graph: &'a Digraph,
        supplies: &'a [i64],
        lower_bounds: &'a [i64],
        capacities: &'a [i64],
        costs: &'a [C],
    ) -> Result<Self, NetworkError> {
        confirm_counts(
            graph,
            supplies.len(),
            &[lower_bounds.len(), capacities.len(), costs.len()],
        )?;
        let view = Self {
            graph,
            supplies,
            lower_bounds,
            capacities,
            costs,
        };
        confirm_terms(&view)?;
        Ok(view)
    }
}

/// A minimum-cost flow problem whose counts are confirmed, as a solver reads it:
/// [`Network`] or [`NetworkView`].
pub(crate) trait FlowProblem<C> {
    fn graph(&self) -> &Digraph;

    /// Returns each node's supply, indexed by [`NodeId`](campion_graph::NodeId).
    fn supplies(&self) -> &[i64];

    /// Returns the arc of the edge of index `edge`.
    fn arc(&self, edge: usize) -> Arc<C>;

    /// Returns each edge's arc, in [`EdgeId`] order.
    fn arcs(&self) -> impl Iterator<Item = Arc<C>> + '_ {
        (0..self.graph().edge_count() as usize).map(|edge| self.arc(edge))
    }
}

impl<C: Copy> FlowProblem<C> for Network<C> {
    fn graph(&self) -> &Digraph {
        &self.graph
    }

    fn supplies(&self) -> &[i64] {
        &self.supplies
    }

    fn arc(&self, edge: usize) -> Arc<C> {
        self.arcs[edge]
    }
}

impl<C: Copy> FlowProblem<C> for NetworkView<'_, C> {
    fn graph(&self) -> &Digraph {
        self.graph
    }

    fn supplies(&self) -> &[i64] {
        self.supplies
    }

    fn arc(&self, edge: usize) -> Arc<C> {
        Arc {
            lower: self.lower_bounds[edge],
            capacity: self.capacities[edge],
            cost: self.costs[edge],
        }
    }
}

/// Confirms that there are `supplies` supplies, one per node of `graph`, and that each
/// of `columns`, the lengths of the per-edge input, has one entry per edge.
fn confirm_counts(graph: &Digraph, supplies: usize, columns: &[usize]) -> Result<(), NetworkError> {
    let nodes = graph.node_count();
    if supplies != nodes as usize {
        return Err(NetworkError::SupplyCount { nodes, supplies });
    }
    let edges = graph.edge_count();
    match columns.iter().find(|&&arcs| arcs != edges as usize) {
        Some(&arcs) => Err(NetworkError::ArcCount { edges, arcs }),
        None => Ok(()),
    }
}

/// Confirms the terms of a problem whose counts are confirmed, in the order that
/// [`Network::new`] gives.
fn confirm_terms<C: FlowCost>(problem: &impl FlowProblem<C>) -> Result<(), NetworkError> {
    confirm_arcs(problem)?;
    let total: i128 = problem.supplies().iter().map(|&supply| i128::from(supply)).sum();
    if total != 0 {
        return Err(NetworkError::UnbalancedSupplies { total });
    }
    if 4 * amount_bound(problem) >= i128::from(i64::MAX) {
        return Err(NetworkError::AmountRange);
    }
    if !is_cost_in_range(problem) {
        return Err(NetworkError::CostRange);
    }
    Ok(())
}

/// Confirms what each arc can show on its own.
fn confirm_arcs<C: FlowCost>(problem: &impl FlowProblem<C>) -> Result<(), NetworkError> {
    for (index, arc) in problem.arcs().enumerate() {
        let edge = EdgeId::new(index as u32);
        if arc.lower < 0 {
            return Err(NetworkError::NegativeLowerBound { edge });
        }
        if arc.lower > arc.capacity {
            return Err(NetworkError::LowerAboveCapacity { edge });
        }
        if !arc.cost.is_valid() || arc.cost.is_infinite() {
            return Err(NetworkError::InvalidCost { edge });
        }
    }
    Ok(())
}

/// Returns B as [the module](self#range) defines it: the sum of the magnitudes of the
/// supplies plus, over the edges, each finite capacity and the lower bound of each
/// infinite one.
pub(crate) fn amount_bound<C>(problem: &impl FlowProblem<C>) -> i128 {
    let supply_total: i128 = problem.supplies().iter().map(|&supply| i128::from(supply).abs()).sum();
    let arc_total: i128 = problem
        .arcs()
        .map(|arc| i128::from(if arc.is_infinite() { arc.lower } else { arc.capacity }))
        .sum();
    supply_total + arc_total
}

/// Returns whether kC stays finite, for k and C as [the module](self#range) defines
/// them. Doubling is exact on both cost types until it reaches infinity.
fn is_cost_in_range<C: FlowCost>(problem: &impl FlowProblem<C>) -> bool {
    let magnitude = |cost: C| if cost < C::ZERO { C::ZERO.minus(cost) } else { cost };
    let largest = problem
        .arcs()
        .map(|arc| magnitude(arc.cost))
        .fold(C::ZERO, |largest, cost| if cost > largest { cost } else { largest });
    let doublings = (4 * u64::from(problem.graph().node_count()))
        .next_power_of_two()
        .ilog2();
    let bound = (0..doublings).fold(largest, |bound, _| bound.plus(bound));
    !bound.is_infinite()
}

/// The reason a [`Network`] could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkError {
    /// There is not one supply per node.
    SupplyCount { nodes: u32, supplies: usize },
    /// There is not one arc per edge.
    ArcCount { edges: u32, arcs: usize },
    /// The arc of `edge` has a lower bound below zero.
    NegativeLowerBound { edge: EdgeId },
    /// The arc of `edge` has a lower bound above its capacity.
    LowerAboveCapacity { edge: EdgeId },
    /// The arc of `edge` has a cost that is infinite, NaN or negative infinity.
    InvalidCost { edge: EdgeId },
    /// The supplies sum to `total` rather than zero.
    UnbalancedSupplies { total: i128 },
    /// The supplies, bounds and capacities are too large for the amounts of a solve,
    /// as [the module documentation](self#range) describes.
    AmountRange,
    /// The costs are too large in magnitude for the sums of a solve, as
    /// [the module documentation](self#range) describes.
    CostRange,
}

impl Display for NetworkError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::SupplyCount { nodes, supplies } => {
                write!(formatter, "the graph has {nodes} nodes but {supplies} supplies")
            }
            Self::ArcCount { edges, arcs } => write!(formatter, "the graph has {edges} edges but {arcs} arcs"),
            Self::NegativeLowerBound { edge } => {
                write!(formatter, "edge {} has a negative lower bound", edge.index())
            }
            Self::LowerAboveCapacity { edge } => {
                write!(formatter, "edge {} has a lower bound above its capacity", edge.index())
            }
            Self::InvalidCost { edge } => write!(formatter, "edge {} has a cost that is not finite", edge.index()),
            Self::UnbalancedSupplies { total } => write!(formatter, "the supplies sum to {total} rather than zero"),
            Self::AmountRange => write!(formatter, "the amounts could overflow a solve"),
            Self::CostRange => write!(formatter, "the costs could overflow a solve"),
        }
    }
}

impl Error for NetworkError {}

#[cfg(feature = "formats")]
mod dimacs {
    use std::iter::zip;

    use campion_graph::formats::min::CostNetwork;

    use super::{Arc, Network, NetworkError};

    /// Builds a network from a DIMACS `p min` file that
    /// [`min::read`](campion_graph::formats::min::read) has read, with the checks of
    /// [`Network::new`].
    ///
    /// ```
    /// use campion_flow::Network;
    /// use campion_graph::formats::min;
    ///
    /// let file = min::read(b"p min 2 1\nn 1 3\nn 2 -3\na 1 2 0 9223372036854775807 -1\n")?;
    /// let network = Network::try_from(file)?;
    /// assert!(network.arcs()[0].is_infinite());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    impl TryFrom<CostNetwork> for Network<i64> {
        type Error = NetworkError;

        fn try_from(file: CostNetwork) -> Result<Self, NetworkError> {
            let edges = file.graph.edge_count();
            for column in [&file.lower_bounds, &file.capacities, &file.costs] {
                if column.len() != edges as usize {
                    return Err(NetworkError::ArcCount {
                        edges,
                        arcs: column.len(),
                    });
                }
            }
            let terms = zip(zip(file.lower_bounds, file.capacities), file.costs);
            let arcs = terms
                .map(|((lower, capacity), cost)| Arc { lower, capacity, cost })
                .collect();
            Network::new(file.graph, file.supplies, arcs)
        }
    }

    impl Network<i64> {
        /// Returns this network as [`min::write`](campion_graph::formats::min::write)
        /// takes it.
        pub fn to_dimacs(&self) -> CostNetwork {
            let column = |value: fn(&Arc<i64>) -> i64| self.arcs.iter().map(value).collect();
            CostNetwork {
                graph: self.graph.clone(),
                supplies: self.supplies.clone(),
                lower_bounds: column(|arc| arc.lower),
                capacities: column(|arc| arc.capacity),
                costs: column(|arc| arc.cost),
            }
        }
    }
}
