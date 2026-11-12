use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, NodeId};

use super::{Instance, RatioCycle};
use crate::howard::Fault;
use crate::single_source::CycleViolation;

impl Instance<'_> {
    /// Checks that `found` holds a cycle of its claimed ratio and potentials that prove no
    /// cycle has a lower one, by the steps that [the module documentation](super#certificate)
    /// gives. It is exact for any claim.
    pub fn check_ratio_cycle(&self, found: &RatioCycle) -> Result<(), Violation> {
        self.paths.check_cycle(&found.cycle).map_err(Violation::Cycle)?;
        let network = self.network();
        // A checked cycle is a closed walk, made of cycles that each take a positive time.
        let ratio = network
            .ratio_of(&found.cycle.edges)
            .expect("the instance has no cycle of zero total time");
        if ratio != found.ratio {
            return Err(Violation::WrongRatio);
        }
        Ok(network.confirm_potentials(&found.potentials, found.ratio)?)
    }

    /// Checks that `order` holds every node once, with every edge of finite weight from an
    /// earlier node to a later one, which proves that no such edges close a cycle. It uses
    /// no arithmetic, so it is exact.
    pub fn check_acyclic(&self, order: &[NodeId]) -> Result<(), Violation> {
        Ok(self.network().check_acyclic(order)?)
    }
}

/// The reason a claimed result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The edges do not form a cycle of edges of finite weight.
    Cycle(CycleViolation),
    /// The cycle's weight over its time is not the claimed ratio.
    WrongRatio,
    /// A result needs one potential per node.
    PotentialCount { nodes: u32, potentials: usize },
    /// This edge has a negative reduced weight, so the potentials do not prove that no
    /// cycle has a lower ratio.
    NegativeReducedWeight { edge: EdgeId },
    /// An order needs every node once.
    OrderLength { nodes: u32, order: usize },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice in the order.
    RepeatedNode { node: NodeId },
    /// This edge of finite weight does not run from an earlier node to a later one.
    BackwardEdge { edge: EdgeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cycle(violation) => violation.fmt(formatter),
            Self::WrongRatio => write!(formatter, "the cycle does not have the claimed ratio"),
            Self::PotentialCount { nodes, potentials } => {
                write!(formatter, "the graph has {nodes} nodes but {potentials} potentials")
            }
            Self::NegativeReducedWeight { edge } => {
                write!(formatter, "edge {} has a negative reduced weight", edge.index())
            }
            Self::OrderLength { nodes, order } => {
                write!(formatter, "the graph has {nodes} nodes but the order {order}")
            }
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice in the order", node.index()),
            Self::BackwardEdge { edge } => write!(formatter, "edge {} runs backwards in the order", edge.index()),
        }
    }
}

impl Error for Violation {}

impl From<Fault> for Violation {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::PotentialCount { nodes, potentials } => Self::PotentialCount { nodes, potentials },
            Fault::NegativeReducedWeight { edge } => Self::NegativeReducedWeight { edge },
            Fault::OrderLength { nodes, order } => Self::OrderLength { nodes, order },
            Fault::UnknownNode { node } => Self::UnknownNode { node },
            Fault::RepeatedNode { node } => Self::RepeatedNode { node },
            Fault::BackwardEdge { edge } => Self::BackwardEdge { edge },
        }
    }
}
