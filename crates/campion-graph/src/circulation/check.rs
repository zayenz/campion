use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use super::Instance;
use crate::{EdgeId, NodeId};

impl Instance {
    /// Checks that `flows` holds a flow per edge within its bounds, and that each node's
    /// outflow minus its inflow is its supply, as [the module](super#checking) describes.
    ///
    /// ```
    /// use campion_graph::circulation::{Instance, Violation};
    /// use campion_graph::{Digraph, NodeId};
    ///
    /// // A cycle of two arcs, each of which must carry 1 or 2.
    /// let graph = Digraph::from_edges(2, &[0, 1], &[1, 0])?;
    /// let instance = Instance::new(graph, vec![0, 0], vec![1, 1], vec![2, 2])?;
    ///
    /// assert_eq!(instance.check_flow(&[2, 2]), Ok(()));
    /// assert_eq!(
    ///     instance.check_flow(&[2, 1]),
    ///     Err(Violation::Unbalanced { node: NodeId::new(0) })
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_flow(&self, flows: &[i64]) -> Result<(), Violation> {
        if flows.len() != self.lower_bounds.len() {
            return Err(Violation::FlowCount {
                edges: self.graph.edge_count(),
                flows: flows.len(),
            });
        }
        let bounds = zip(&self.lower_bounds, &self.upper_bounds);
        for (index, (&flow, (&lower, &upper))) in zip(flows, bounds).enumerate() {
            if flow < lower || flow > upper || flow.is_infinite() {
                return Err(Violation::OutOfBounds {
                    edge: EdgeId::new(index as u32),
                });
            }
        }
        for (index, net_outflow) in self.net_outflows(flows).into_iter().enumerate() {
            let node = NodeId::new(index as u32);
            match net_outflow {
                None => return Err(Violation::FlowRange { node }),
                Some(net_outflow) if net_outflow != self.supplies[index] => {
                    return Err(Violation::Unbalanced { node });
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    /// Checks that `barrier` is a set of nodes whose requirement exceeds the capacity of
    /// the edges entering it net of the lower bounds of those leaving it, which proves
    /// that no flow meets the supplies, as [the module](super#checking) describes.
    ///
    /// ```
    /// use campion_graph::circulation::{Instance, Violation};
    /// use campion_graph::{Digraph, NodeId};
    ///
    /// // Node 1 demands 3, and the one arc into it takes 2 at most.
    /// let graph = Digraph::from_edges(2, &[0], &[1])?;
    /// let instance = Instance::new(graph, vec![3, -3], vec![0], vec![2])?;
    ///
    /// assert_eq!(instance.check_barrier(&[NodeId::new(1)]), Ok(()));
    /// assert_eq!(
    ///     instance.check_barrier(&[NodeId::new(0)]),
    ///     Err(Violation::RequirementMet { requirement: -3, capacity: 0 })
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_barrier(&self, barrier: &[NodeId]) -> Result<(), Violation> {
        let is_inside = self.membership(barrier)?;
        let requirement: i64 = barrier.iter().map(|node| -self.supplies[node.index()]).sum();
        let mut capacity = 0;
        let arcs = zip(&self.lower_bounds, &self.upper_bounds);
        for (index, (&[tail, head], (&lower, &upper))) in zip(self.graph.edges(), arcs).enumerate() {
            match (is_inside[tail.index()], is_inside[head.index()]) {
                (false, true) if upper.is_infinite() => {
                    return Err(Violation::InfiniteInflow {
                        edge: EdgeId::new(index as u32),
                    });
                }
                (false, true) => capacity += upper,
                (true, false) => capacity -= lower,
                _ => {}
            }
        }
        if requirement <= capacity {
            return Err(Violation::RequirementMet { requirement, capacity });
        }
        Ok(())
    }

    /// Returns each node's outflow minus its inflow under `flows`, or `None` for a node
    /// whose sums leave the range. The flows are finite and within their bounds.
    fn net_outflows(&self, flows: &[i64]) -> Vec<Option<i64>> {
        let mut outflows = vec![Some(0_i64); self.supplies.len()];
        let mut inflows = outflows.clone();
        for (&[tail, head], &flow) in zip(self.graph.edges(), flows) {
            let outflow = &mut outflows[tail.index()];
            *outflow = outflow.and_then(|sum| sum.checked_add(flow));
            let inflow = &mut inflows[head.index()];
            *inflow = inflow.and_then(|sum| sum.checked_add(flow));
        }
        zip(outflows, inflows)
            .map(|(outflow, inflow)| outflow?.checked_sub(inflow?))
            .collect()
    }

    /// Returns, per node, whether `barrier` holds it, refusing a node that is not in the
    /// graph or that it holds twice.
    fn membership(&self, barrier: &[NodeId]) -> Result<Vec<bool>, Violation> {
        let mut is_inside = vec![false; self.supplies.len()];
        for &node in barrier {
            let Some(inside) = is_inside.get_mut(node.index()) else {
                return Err(Violation::UnknownNode { node });
            };
            if *inside {
                return Err(Violation::RepeatedNode { node });
            }
            *inside = true;
        }
        Ok(is_inside)
    }
}

/// The reason a claimed flow or barrier was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There is not exactly one flow per edge.
    FlowCount { edges: u32, flows: usize },
    /// This edge's flow is below its lower bound, above its upper bound, or infinite.
    OutOfBounds { edge: EdgeId },
    /// The flows at this node sum past the range of `i64`.
    FlowRange { node: NodeId },
    /// This node's outflow minus its inflow is not its supply.
    Unbalanced { node: NodeId },
    /// The barrier holds a node that is not in the graph.
    UnknownNode { node: NodeId },
    /// The barrier holds this node twice.
    RepeatedNode { node: NodeId },
    /// This edge enters the barrier with an infinite upper bound, so no requirement exceeds
    /// what can enter.
    InfiniteInflow { edge: EdgeId },
    /// The barrier's requirement is within the capacity of the edges entering it net of the
    /// lower bounds of those leaving it.
    RequirementMet { requirement: i64, capacity: i64 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlowCount { edges, flows } => write!(formatter, "{flows} flows do not match {edges} edges"),
            Self::OutOfBounds { edge } => write!(formatter, "the flow of edge {} is out of bounds", edge.index()),
            Self::FlowRange { node } => {
                write!(formatter, "the flows at node {} sum past the range", node.index())
            }
            Self::Unbalanced { node } => {
                write!(formatter, "the net outflow of node {} is not its supply", node.index())
            }
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "the barrier holds node {} twice", node.index()),
            Self::InfiniteInflow { edge } => {
                write!(
                    formatter,
                    "edge {} enters the barrier with no upper bound",
                    edge.index()
                )
            }
            Self::RequirementMet { requirement, capacity } => write!(
                formatter,
                "the barrier requires {requirement}, within the capacity {capacity} of its edges"
            ),
        }
    }
}

impl Error for Violation {}
