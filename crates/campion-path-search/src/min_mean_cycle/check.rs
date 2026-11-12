use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_graph::{EdgeId, NodeId};

use super::{Instance, Mean, MeanCycle};
use crate::single_source::CycleViolation;

impl Instance<'_> {
    /// Checks that `found` holds a cycle of its claimed mean and potentials that prove no
    /// cycle has a lower one, by the steps that [the module documentation](super#certificate)
    /// gives. It is exact for any claim.
    pub fn check_mean_cycle(&self, found: &MeanCycle) -> Result<(), Violation> {
        self.paths.check_cycle(&found.cycle).map_err(Violation::Cycle)?;
        // A checked cycle has at most n edges of finite weight, so the range rule keeps
        // their sum below nW.
        let weight = found.cycle.edges.iter().map(|edge| self.weights()[edge.index()]).sum();
        let arcs = found.cycle.edges.len() as u32;
        if Mean::new(weight, arcs) != Some(found.mean) {
            return Err(Violation::WrongMean);
        }
        self.confirm_potentials(&found.potentials, found.mean)
    }

    /// Checks that `order` holds every node once, with every edge of finite weight from an
    /// earlier node to a later one, which proves that no such edges close a cycle. It uses
    /// no arithmetic, so it is exact.
    pub fn check_acyclic(&self, order: &[NodeId]) -> Result<(), Violation> {
        let nodes = self.graph().node_count();
        if order.len() != nodes as usize {
            return Err(Violation::OrderLength {
                nodes,
                order: order.len(),
            });
        }
        let mut positions = vec![None; nodes as usize];
        for (position, &node) in order.iter().enumerate() {
            match positions.get_mut(node.index()) {
                None => return Err(Violation::UnknownNode { node }),
                Some(Some(_)) => return Err(Violation::RepeatedNode { node }),
                Some(slot) => *slot = Some(position),
            }
        }
        for (position, &[from, to]) in self.graph().edges().iter().enumerate() {
            let edge = EdgeId::new(position as u32);
            if self.is_present(edge) && positions[from.index()] >= positions[to.index()] {
                return Err(Violation::BackwardEdge { edge });
            }
        }
        Ok(())
    }

    /// Confirms a potential per node, under which every edge of finite weight has a reduced
    /// weight q·w − p + d(u) − d(v) that is not negative, computed in `i128`.
    fn confirm_potentials(&self, potentials: &[i64], mean: Mean) -> Result<(), Violation> {
        let nodes = self.graph().node_count();
        if potentials.len() != nodes as usize {
            return Err(Violation::PotentialCount {
                nodes,
                potentials: potentials.len(),
            });
        }
        let potential = |node: NodeId| i128::from(potentials[node.index()]);
        for (position, (&[from, to], &weight)) in zip(self.graph().edges(), self.weights()).enumerate() {
            let edge = EdgeId::new(position as u32);
            if !self.is_present(edge) {
                continue;
            }
            let scaled = i128::from(weight) * i128::from(mean.arcs()) - i128::from(mean.weight());
            if scaled + potential(from) - potential(to) < 0 {
                return Err(Violation::NegativeReducedWeight { edge });
            }
        }
        Ok(())
    }
}

/// The reason a claimed result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The edges do not form a cycle of edges of finite weight.
    Cycle(CycleViolation),
    /// The cycle's weight over its length is not the claimed mean.
    WrongMean,
    /// A result needs one potential per node.
    PotentialCount { nodes: u32, potentials: usize },
    /// This edge has a negative reduced weight, so the potentials do not prove that no
    /// cycle has a lower mean.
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
            Self::WrongMean => write!(formatter, "the cycle does not have the claimed mean"),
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
