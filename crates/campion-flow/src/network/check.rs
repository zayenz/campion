use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Direction, SolutionChecker};
use campion_graph::{ArcId, EdgeId, NodeId};

use super::Network;
use crate::FlowCost;

/// A flow and node potentials that prove it optimal, as
/// [the module documentation](super#certificates) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct OptimalFlow<C> {
    /// Each edge's flow, indexed by [`EdgeId`].
    pub flows: Vec<i64>,
    /// Each node's potential, indexed by [`NodeId`].
    pub potentials: Vec<C>,
}

/// A set of nodes whose net demand exceeds what can enter it, which proves that no
/// flow is feasible, as [the module documentation](super#certificates) describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InfeasibleCut {
    /// Whether each node is in the set, indexed by [`NodeId`].
    pub inside: Vec<bool>,
}

/// A feasible flow and a negative cycle of infinite edges, which prove that the cost
/// has no lower bound, as [the module documentation](super#certificates) describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnboundedCycle {
    /// Each edge's flow in a feasible flow, indexed by [`EdgeId`].
    pub flows: Vec<i64>,
    /// The edges in cycle order: each leaves the node where the one before it
    /// ends, and the last enters the node where the first leaves. A self-loop is a
    /// cycle of one edge.
    pub cycle: Vec<EdgeId>,
}

/// The outcome of a solve, with the certificate that the matching check of [`Network`]
/// confirms: [`check_optimal`](Network::check_optimal),
/// [`check_infeasible`](Network::check_infeasible) or
/// [`check_unbounded`](Network::check_unbounded).
#[derive(Debug, Clone, PartialEq)]
pub enum FlowOutcome<C> {
    Optimal(OptimalFlow<C>),
    Infeasible(InfeasibleCut),
    Unbounded(UnboundedCycle),
}

/// Confirms that a flow per edge is feasible, as [`Network::check_flow`] does, and
/// returns its cost. This does not prove the flow optimal.
impl<C: FlowCost> SolutionChecker for Network<C> {
    type Cost = C;
    type Assignment = Vec<i64>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, flows: &Vec<i64>) -> Result<C, Violation> {
        self.check_flow(flows)
    }
}

impl<C: FlowCost> Network<C> {
    /// Checks that `flows`, one per edge, is a feasible flow, and returns its cost,
    /// summed in ascending edge id order with checked products. This does not prove
    /// the flow optimal: [`check_optimal`](Self::check_optimal) does.
    pub fn check_flow(&self, flows: &[i64]) -> Result<C, Violation> {
        self.confirm_feasible(flows)?;
        self.flow_cost(flows)
    }

    /// Checks that a flow is optimal, by confirming that it is feasible and that its
    /// potentials leave no residual arc with a negative reduced cost, and returns its
    /// cost. On `i64` this is a proof, and on `f64` only as
    /// [the module documentation](super#f64) says.
    ///
    /// ```
    /// use campion_flow::{Arc, Network, OptimalFlow, Violation};
    /// use campion_graph::{ArcId, Digraph};
    ///
    /// let graph = Digraph::from_edges(2, &[0, 0], &[1, 1])?;
    /// let arcs = vec![Arc { lower: 0, capacity: 2, cost: 1 }, Arc { lower: 0, capacity: 2, cost: 3 }];
    /// let network = Network::new(graph, vec![2, -2], arcs)?;
    ///
    /// let cheap = OptimalFlow { flows: vec![2, 0], potentials: vec![0, 2] };
    /// assert_eq!(network.check_optimal(&cheap), Ok(2));
    /// let dear = OptimalFlow { flows: vec![0, 2], potentials: vec![0, 3] };
    /// let violation = Violation::NegativeReducedCost { arc: ArcId::new(0) };
    /// assert_eq!(network.check_optimal(&dear), Err(violation));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_optimal(&self, optimal: &OptimalFlow<C>) -> Result<C, Violation> {
        let cost = self.check_flow(&optimal.flows)?;
        self.confirm_potentials(&optimal.potentials)?;
        self.confirm_reduced_costs(&optimal.flows, &optimal.potentials)?;
        Ok(cost)
    }

    /// Checks that a set of nodes proves the network infeasible: no infinite edge
    /// enters it, and its net demand exceeds the capacity of the edges that enter it
    /// minus the lower bounds of the edges that leave it. Amounts are exact on both
    /// cost types, so this is a proof.
    ///
    /// ```
    /// use campion_flow::{Arc, InfeasibleCut, Network, Violation};
    /// use campion_graph::Digraph;
    ///
    /// // Node 1 demands 3 units, but its only arc carries at most 2.
    /// let graph = Digraph::from_edges(2, &[0], &[1])?;
    /// let network = Network::new(graph, vec![3, -3], vec![Arc { lower: 0, capacity: 2, cost: 1 }])?;
    ///
    /// assert_eq!(network.check_infeasible(&InfeasibleCut { inside: vec![false, true] }), Ok(()));
    /// let everything = InfeasibleCut { inside: vec![true, true] };
    /// assert_eq!(network.check_infeasible(&everything), Err(Violation::DemandCovered));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_infeasible(&self, cut: &InfeasibleCut) -> Result<(), Violation> {
        let inside = &cut.inside;
        let nodes = self.graph.node_count();
        if inside.len() != nodes as usize {
            return Err(Violation::CutSize {
                nodes,
                flags: inside.len(),
            });
        }
        let demand: i128 = zip(inside, &self.supplies)
            .filter(|&(&is_inside, _)| is_inside)
            .map(|(_, &supply)| -i128::from(supply))
            .sum();
        let mut room = 0_i128;
        for (index, (&[tail, head], arc)) in zip(self.graph.edges(), &self.arcs).enumerate() {
            match (inside[tail.index()], inside[head.index()]) {
                (false, true) if arc.is_infinite() => {
                    return Err(Violation::InfiniteEntering {
                        edge: EdgeId::new(index as u32),
                    });
                }
                (false, true) => room += i128::from(arc.capacity),
                (true, false) => room -= i128::from(arc.lower),
                _ => {}
            }
        }
        if demand <= room {
            return Err(Violation::DemandCovered);
        }
        Ok(())
    }

    /// Checks that a feasible flow and a cycle of infinite edges with a negative total
    /// cost prove the network unbounded. The cost is summed from zero in cycle order.
    /// On `i64` this is a proof, and on `f64` only as
    /// [the module documentation](super#f64) says.
    ///
    /// ```
    /// use campion_flow::{Arc, Network, UnboundedCycle, Violation};
    /// use campion_graph::{Digraph, EdgeId};
    ///
    /// // Going round nodes 0 and 1 earns a unit each time.
    /// let graph = Digraph::from_edges(2, &[0, 1], &[1, 0])?;
    /// let infinite = |cost| Arc { lower: 0, capacity: i64::MAX, cost };
    /// let network = Network::new(graph, vec![0, 0], vec![infinite(-2), infinite(1)])?;
    ///
    /// let cycle = vec![EdgeId::new(0), EdgeId::new(1)];
    /// assert_eq!(network.check_unbounded(&UnboundedCycle { flows: vec![0, 0], cycle }), Ok(()));
    /// let open = UnboundedCycle { flows: vec![0, 0], cycle: vec![EdgeId::new(0)] };
    /// assert_eq!(network.check_unbounded(&open), Err(Violation::OpenCycle));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_unbounded(&self, unbounded: &UnboundedCycle) -> Result<(), Violation> {
        self.confirm_feasible(&unbounded.flows)?;
        let cost = self.infinite_cycle_cost(&unbounded.cycle)?;
        if cost >= C::ZERO {
            return Err(Violation::CycleNotNegative);
        }
        Ok(())
    }

    /// Confirms that `cycle` is a closed walk of at most n infinite edges, and returns
    /// its cost, summed from zero in cycle order.
    fn infinite_cycle_cost(&self, cycle: &[EdgeId]) -> Result<C, Violation> {
        let nodes = self.graph.node_count();
        if cycle.is_empty() || cycle.len() > nodes as usize {
            return Err(Violation::CycleLength {
                edges: cycle.len(),
                nodes,
            });
        }
        let start = cycle[0];
        let Some(&[start_node, _]) = self.graph.edges().get(start.index()) else {
            return Err(Violation::UnknownEdge { edge: start });
        };
        let mut node = start_node;
        let mut cost = C::ZERO;
        for &edge in cycle {
            let Some(arc) = self.arcs.get(edge.index()) else {
                return Err(Violation::UnknownEdge { edge });
            };
            let [tail, head] = self.graph.ends(edge);
            if tail != node {
                return Err(Violation::BrokenCycle { edge });
            }
            if !arc.is_infinite() {
                return Err(Violation::FiniteEdge { edge });
            }
            cost = cost.checked_plus(arc.cost).ok_or(Violation::CostOverflow)?;
            node = head;
        }
        if node != start_node {
            return Err(Violation::OpenCycle);
        }
        Ok(cost)
    }

    /// Confirms that `flows` has one flow per edge within its bounds and that each
    /// node's outflow minus its inflow is its supply, summed exactly.
    fn confirm_feasible(&self, flows: &[i64]) -> Result<(), Violation> {
        let edges = self.graph.edge_count();
        if flows.len() != edges as usize {
            return Err(Violation::FlowCount {
                edges,
                flows: flows.len(),
            });
        }
        let mut balances = vec![0_i128; self.supplies.len()];
        for (index, (&flow, arc)) in zip(flows, &self.arcs).enumerate() {
            if flow < arc.lower || flow > arc.capacity {
                return Err(Violation::OutOfBounds {
                    edge: EdgeId::new(index as u32),
                });
            }
            let [tail, head] = self.graph.edges()[index];
            balances[tail.index()] += i128::from(flow);
            balances[head.index()] -= i128::from(flow);
        }
        let unbalanced = zip(&balances, &self.supplies).position(|(&balance, &supply)| balance != i128::from(supply));
        match unbalanced {
            Some(position) => Err(Violation::Unbalanced {
                node: NodeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    /// Returns the cost of `flows`, as [`check_flow`](Self::check_flow) sums it.
    fn flow_cost(&self, flows: &[i64]) -> Result<C, Violation> {
        zip(flows, &self.arcs).try_fold(C::ZERO, |total, (&flow, arc)| {
            let product = arc.cost.times(flow).ok_or(Violation::CostOverflow)?;
            total.checked_plus(product).ok_or(Violation::CostOverflow)
        })
    }

    fn confirm_potentials(&self, potentials: &[C]) -> Result<(), Violation> {
        let nodes = self.graph.node_count();
        if potentials.len() != nodes as usize {
            return Err(Violation::PotentialCount {
                nodes,
                potentials: potentials.len(),
            });
        }
        match potentials
            .iter()
            .position(|potential| !potential.is_valid() || potential.is_infinite())
        {
            Some(position) => Err(Violation::InvalidPotential {
                node: NodeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    /// Confirms that no residual arc has a negative reduced cost. A forward arc is
    /// residual below the capacity, and its reduced cost is c + π(tail) − π(head). A
    /// backward arc is residual above the lower bound, with the opposite reduced cost.
    fn confirm_reduced_costs(&self, flows: &[i64], potentials: &[C]) -> Result<(), Violation> {
        for (index, (&[tail, head], (&flow, arc))) in zip(self.graph.edges(), zip(flows, &self.arcs)).enumerate() {
            let edge = EdgeId::new(index as u32);
            let forward = ArcId::new(2 * edge.index() as u32);
            let sign = arc
                .cost
                .reduced_cost_sign(potentials[tail.index()], potentials[head.index()])
                .ok_or(Violation::ReducedCostRange { edge })?;
            let has_forward_room = arc.is_infinite() || flow < arc.capacity;
            if has_forward_room && sign == Ordering::Less {
                return Err(Violation::NegativeReducedCost { arc: forward });
            }
            if flow > arc.lower && sign == Ordering::Greater {
                return Err(Violation::NegativeReducedCost { arc: forward.rev() });
            }
        }
        Ok(())
    }
}

/// The reason a check refused a claimed result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There is not one flow per edge.
    FlowCount { edges: u32, flows: usize },
    /// The flow of `edge` is below its lower bound or above its capacity.
    OutOfBounds { edge: EdgeId },
    /// What leaves `node` minus what enters it is not its supply.
    Unbalanced { node: NodeId },
    /// A cost total, a product of flow and cost or a cycle's cost is not a finite
    /// cost.
    CostOverflow,
    /// There is not one potential per node.
    PotentialCount { nodes: u32, potentials: usize },
    /// The potential of `node` is infinite, NaN or negative infinity.
    InvalidPotential { node: NodeId },
    /// The reduced cost of `edge` is not finite, which only `f64` can give.
    ReducedCostRange { edge: EdgeId },
    /// `arc` is residual and has a negative reduced cost, so the flow is not optimal
    /// or the potentials do not show it. Arc `2e` is edge `e` forward and `2e + 1`
    /// backward, as [`ArcId`] numbers them.
    NegativeReducedCost { arc: ArcId },
    /// There is not one flag per node.
    CutSize { nodes: u32, flags: usize },
    /// The infinite `edge` enters the set, so the set can take any amount.
    InfiniteEntering { edge: EdgeId },
    /// The edges that enter the set can cover its net demand.
    DemandCovered,
    /// The cycle has no edges, or more than there are nodes.
    CycleLength { edges: usize, nodes: u32 },
    /// The network has no edge `edge`.
    UnknownEdge { edge: EdgeId },
    /// `edge` does not leave the node where the edge before it ends.
    BrokenCycle { edge: EdgeId },
    /// `edge` of the cycle has a finite capacity.
    FiniteEdge { edge: EdgeId },
    /// The last edge of the cycle does not end where the first starts.
    OpenCycle,
    /// The cycle's cost is not below zero.
    CycleNotNegative,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlowCount { edges, flows } => write!(formatter, "the network has {edges} edges but {flows} flows"),
            Self::OutOfBounds { edge } => write!(formatter, "the flow of edge {} is out of bounds", edge.index()),
            Self::Unbalanced { node } => {
                write!(formatter, "the flow at node {} does not match its supply", node.index())
            }
            Self::CostOverflow => write!(formatter, "a cost is not finite"),
            Self::PotentialCount { nodes, potentials } => {
                write!(formatter, "the network has {nodes} nodes but {potentials} potentials")
            }
            Self::InvalidPotential { node } => {
                write!(formatter, "the potential of node {} is not finite", node.index())
            }
            Self::ReducedCostRange { edge } => {
                write!(formatter, "the reduced cost of edge {} is not finite", edge.index())
            }
            Self::NegativeReducedCost { arc } => {
                let direction = if arc.is_forward() { "forward" } else { "backward" };
                write!(
                    formatter,
                    "edge {} has a residual {direction} arc of negative reduced cost",
                    arc.edge().index()
                )
            }
            Self::CutSize { nodes, flags } => write!(formatter, "the network has {nodes} nodes but {flags} flags"),
            Self::InfiniteEntering { edge } => {
                write!(formatter, "the infinite edge {} enters the set", edge.index())
            }
            Self::DemandCovered => write!(formatter, "the edges entering the set can cover its demand"),
            Self::CycleLength { edges, nodes } => {
                write!(formatter, "a cycle of {edges} edges in a network of {nodes} nodes")
            }
            Self::UnknownEdge { edge } => write!(formatter, "the network has no edge {}", edge.index()),
            Self::BrokenCycle { edge } => {
                write!(formatter, "edge {} does not continue the cycle", edge.index())
            }
            Self::FiniteEdge { edge } => write!(formatter, "edge {} of the cycle is finite", edge.index()),
            Self::OpenCycle => write!(formatter, "the cycle does not close"),
            Self::CycleNotNegative => write!(formatter, "the cycle's cost is not negative"),
        }
    }
}

impl Error for Violation {}
