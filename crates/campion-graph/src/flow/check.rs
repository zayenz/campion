use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, Direction, SolutionChecker};

use super::Instance;
use crate::assignment::magnitude;
use crate::{ArcId, EdgeId, NodeId};

/// Decides whether a claimed flow per edge is feasible, and returns its value, summed
/// in ascending id order as the solver sums it. This does not prove the flow maximum:
/// see [`Instance::check_cut`] for what does.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<C>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn recompute_cost(&self, flows: &Vec<C>) -> Result<C, Violation> {
        self.feasible_value(flows)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `flows` is a maximum flow and that `source_side` is a minimum cut, by
    /// confirming that the flow is feasible and that the two have the same value. The
    /// [module documentation](super#checking) says why that suffices. On `i64` this is a
    /// proof, and on `f64` only as [that documentation](super#f64) says.
    ///
    /// ```
    /// use campion_graph::flow::{Instance, Violation};
    /// use campion_graph::{Digraph, NodeId};
    ///
    /// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let instance = Instance::directed(&graph, &[4_i64, 2], NodeId::new(0), NodeId::new(2))?;
    ///
    /// assert_eq!(instance.check_cut(&[2, 2], &[true, true, false]), Ok(()));
    /// assert_eq!(instance.check_cut(&[2, 2], &[true, false, false]), Err(Violation::CutValue));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_cut(&self, flows: &[C], source_side: &[bool]) -> Result<(), Violation> {
        let value = self.feasible_value(flows)?;
        self.confirm_sides(source_side)?;
        if self.cut_value(source_side)? != value {
            return Err(Violation::CutValue);
        }
        Ok(())
    }

    /// Checks that `path` proves an outcome infeasible: it must be a walk from the
    /// source to the sink along arcs of infinite capacity, because every cut crosses
    /// such a walk. On `i64` this is a proof, and on `f64` only as
    /// [the module documentation](super#f64) says.
    ///
    /// ```
    /// use campion_graph::flow::{Instance, Violation};
    /// use campion_graph::{ArcId, Digraph, NodeId};
    ///
    /// let graph = Digraph::from_edges(2, &[0], &[1])?;
    /// let capacities = [i64::MAX];
    /// let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(1))?;
    ///
    /// assert_eq!(instance.check_path(&[ArcId::new(0)]), Ok(()));
    /// assert_eq!(instance.check_path(&[]), Err(Violation::PathEnds));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_path(&self, path: &[ArcId]) -> Result<(), Violation> {
        if path.is_empty() {
            return Err(Violation::PathEnds);
        }
        let mut node = self.source;
        for &arc in path {
            if arc.edge().index() >= self.capacities.len() {
                return Err(Violation::UnknownArc { arc });
            }
            if self.network.head(arc.rev()) != node {
                return Err(Violation::BrokenPath { arc });
            }
            if !self.is_infinite_arc(arc) {
                return Err(Violation::FiniteArc { arc });
            }
            node = self.network.head(arc);
        }
        if node != self.sink {
            return Err(Violation::PathEnds);
        }
        Ok(())
    }

    /// Confirms that `flows` is a feasible flow and returns its value.
    fn feasible_value(&self, flows: &[C]) -> Result<C, Violation> {
        self.confirm_edge_flows(flows)?;
        let totals = self.node_totals(flows);
        self.confirm_balance(&totals)?;
        let source = &totals[self.source.index()];
        Ok(source.outflow.minus(source.inflow))
    }

    /// Confirms what each edge's flow can show on its own.
    fn confirm_edge_flows(&self, flows: &[C]) -> Result<(), Violation> {
        if flows.len() != self.capacities.len() {
            return Err(Violation::FlowCount {
                edges: self.capacities.len() as u32,
                flows: flows.len(),
            });
        }
        for (index, (&flow, &capacity)) in zip(flows, self.capacities).enumerate() {
            let edge = EdgeId::new(index as u32);
            if !flow.is_valid() || magnitude(flow).is_infinite() {
                return Err(Violation::InvalidFlow { edge });
            }
            let [first, second] = self.edges()[index];
            if first == second && flow != C::ZERO {
                return Err(Violation::SelfLoop { edge });
            }
            if self.is_directed() && flow < C::ZERO {
                return Err(Violation::NegativeFlow { edge });
            }
            if magnitude(flow) > capacity {
                return Err(Violation::OverCapacity { edge });
            }
        }
        Ok(())
    }

    /// Returns what enters and leaves each node, in ascending edge id order. A negative
    /// flow runs against its edge, so it swaps the two ends. Self-loops carry nothing.
    fn node_totals(&self, flows: &[C]) -> Vec<NodeTotals<C>> {
        let mut totals = vec![
            NodeTotals {
                inflow: C::ZERO,
                outflow: C::ZERO,
            };
            self.node_count() as usize
        ];
        for (&[first, second], &flow) in zip(self.edges(), flows) {
            let [tail, head] = if flow < C::ZERO {
                [second, first]
            } else {
                [first, second]
            };
            let amount = magnitude(flow);
            let leaving = &mut totals[tail.index()].outflow;
            *leaving = leaving.plus(amount);
            let entering = &mut totals[head.index()].inflow;
            *entering = entering.plus(amount);
        }
        totals
    }

    /// Confirms that no sum saturated and that every node but the terminals balances.
    fn confirm_balance(&self, totals: &[NodeTotals<C>]) -> Result<(), Violation> {
        for (index, node_totals) in totals.iter().enumerate() {
            let node = NodeId::new(index as u32);
            if node_totals.inflow.is_infinite() || node_totals.outflow.is_infinite() {
                return Err(Violation::FlowRange { node });
            }
            let is_terminal = node == self.source || node == self.sink;
            if !is_terminal && node_totals.inflow != node_totals.outflow {
                return Err(Violation::Unbalanced { node });
            }
        }
        Ok(())
    }

    fn confirm_sides(&self, source_side: &[bool]) -> Result<(), Violation> {
        if source_side.len() != self.node_count() as usize {
            return Err(Violation::SideCount {
                nodes: self.node_count(),
                flags: source_side.len(),
            });
        }
        if !source_side[self.source.index()] {
            return Err(Violation::SourceOutside);
        }
        if source_side[self.sink.index()] {
            return Err(Violation::SinkInside);
        }
        Ok(())
    }

    /// Returns the total capacity of the edges that cross the cut, in ascending id
    /// order, which the [range](super#range) keeps finite.
    fn cut_value(&self, source_side: &[bool]) -> Result<C, Violation> {
        let mut value = C::ZERO;
        for (index, (&[first, second], &capacity)) in zip(self.edges(), self.capacities).enumerate() {
            let [first_inside, second_inside] = [first, second].map(|node| source_side[node.index()]);
            let crosses = if self.is_directed() {
                first_inside && !second_inside
            } else {
                first_inside != second_inside
            };
            if !crosses {
                continue;
            }
            if capacity.is_infinite() {
                return Err(Violation::InfiniteCut {
                    edge: EdgeId::new(index as u32),
                });
            }
            value = value.plus(capacity);
        }
        Ok(value)
    }

    /// Returns whether `arc` has infinite capacity. The backward arc of a directed edge
    /// has capacity zero.
    fn is_infinite_arc(&self, arc: ArcId) -> bool {
        (arc.is_forward() || !self.is_directed()) && self.capacities[arc.edge().index()].is_infinite()
    }
}

/// The gross flow through one node.
#[derive(Debug, Clone, Copy)]
struct NodeTotals<C> {
    inflow: C,
    outflow: C,
}

/// The reason a claimed flow, cut or path was refused. On `f64` a refusal can come from
/// rounding alone, as [the module documentation](super#f64) says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There is not exactly one flow per edge.
    FlowCount { edges: u32, flows: usize },
    /// This edge's flow is NaN, infinite, or has no finite magnitude, as `i64::MIN` has
    /// none.
    InvalidFlow { edge: EdgeId },
    /// This self-loop carries flow.
    SelfLoop { edge: EdgeId },
    /// This directed edge has a negative flow.
    NegativeFlow { edge: EdgeId },
    /// This edge's flow is above its capacity.
    OverCapacity { edge: EdgeId },
    /// The flows into or out of this node add up past the range of the cost type.
    FlowRange { node: NodeId },
    /// What enters this node differs from what leaves it.
    Unbalanced { node: NodeId },
    /// There is not exactly one flag per node.
    SideCount { nodes: u32, flags: usize },
    /// The source is not on the source side.
    SourceOutside,
    /// The sink is on the source side.
    SinkInside,
    /// This edge crosses the cut and has infinite capacity.
    InfiniteCut { edge: EdgeId },
    /// The value of the flow differs from the value of the cut.
    CutValue,
    /// There is no such arc.
    UnknownArc { arc: ArcId },
    /// This arc does not leave the node the path has reached.
    BrokenPath { arc: ArcId },
    /// This arc's capacity is finite.
    FiniteArc { arc: ArcId },
    /// The path is empty, or it does not run from the source to the sink.
    PathEnds,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlowCount { edges, flows } => write!(formatter, "{flows} flows do not match {edges} edges"),
            Self::InvalidFlow { edge } => write!(formatter, "the flow on edge {} is not valid", edge.index()),
            Self::SelfLoop { edge } => write!(formatter, "the self-loop {} carries flow", edge.index()),
            Self::NegativeFlow { edge } => {
                write!(formatter, "the directed edge {} has a negative flow", edge.index())
            }
            Self::OverCapacity { edge } => write!(formatter, "the flow on edge {} exceeds its capacity", edge.index()),
            Self::FlowRange { node } => write!(formatter, "the flows at node {} are out of range", node.index()),
            Self::Unbalanced { node } => write!(formatter, "the flows at node {} do not balance", node.index()),
            Self::SideCount { nodes, flags } => write!(formatter, "{flags} flags do not match {nodes} nodes"),
            Self::SourceOutside => write!(formatter, "the source is not on the source side"),
            Self::SinkInside => write!(formatter, "the sink is on the source side"),
            Self::InfiniteCut { edge } => {
                write!(formatter, "the infinite edge {} crosses the cut", edge.index())
            }
            Self::CutValue => write!(formatter, "the flow and the cut have different values"),
            Self::UnknownArc { arc } => write!(formatter, "there is no arc {}", arc.index()),
            Self::BrokenPath { arc } => {
                write!(formatter, "arc {} does not leave the end of the path", arc.index())
            }
            Self::FiniteArc { arc } => write!(formatter, "arc {} has a finite capacity", arc.index()),
            Self::PathEnds => write!(formatter, "the path does not run from the source to the sink"),
        }
    }
}

impl Error for Violation {}
