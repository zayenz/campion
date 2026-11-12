//! The checks of an order and of potentials, which the mean and the ratio share.

use std::iter::zip;

use campion_graph::{EdgeId, NodeId};

use super::CycleNetwork;
use crate::min_ratio_cycle::Ratio;

/// A reason to refuse an order or potentials, which each module's `Violation` takes in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    PotentialCount { nodes: u32, potentials: usize },
    NegativeReducedWeight { edge: EdgeId },
    OrderLength { nodes: u32, order: usize },
    UnknownNode { node: NodeId },
    RepeatedNode { node: NodeId },
    BackwardEdge { edge: EdgeId },
}

impl CycleNetwork<'_> {
    /// Checks that `order` holds every node once, with every edge of finite weight from an
    /// earlier node to a later one, which proves that no such edges close a cycle. It uses
    /// no arithmetic, so it is exact.
    pub(crate) fn check_acyclic(&self, order: &[NodeId]) -> Result<(), Fault> {
        let nodes = self.graph.node_count();
        if order.len() != nodes as usize {
            return Err(Fault::OrderLength {
                nodes,
                order: order.len(),
            });
        }
        let mut positions = vec![None; nodes as usize];
        for (position, &node) in order.iter().enumerate() {
            match positions.get_mut(node.index()) {
                None => return Err(Fault::UnknownNode { node }),
                Some(Some(_)) => return Err(Fault::RepeatedNode { node }),
                Some(slot) => *slot = Some(position),
            }
        }
        for (position, &[from, to]) in self.graph.edges().iter().enumerate() {
            let edge = EdgeId::new(position as u32);
            if self.is_present(edge) && positions[from.index()] >= positions[to.index()] {
                return Err(Fault::BackwardEdge { edge });
            }
        }
        Ok(())
    }

    /// Confirms a potential per node, under which every edge of finite weight has a reduced
    /// weight q·w − p·t + d(u) − d(v) that is not negative for the ratio p / q, computed in
    /// `i128`, which holds it for any potentials.
    pub(crate) fn confirm_potentials(&self, potentials: &[i64], ratio: Ratio) -> Result<(), Fault> {
        let nodes = self.graph.node_count();
        if potentials.len() != nodes as usize {
            return Err(Fault::PotentialCount {
                nodes,
                potentials: potentials.len(),
            });
        }
        let potential = |node: NodeId| i128::from(potentials[node.index()]);
        for (position, (&[from, to], &weight)) in zip(self.graph.edges(), self.weights).enumerate() {
            let edge = EdgeId::new(position as u32);
            if !self.is_present(edge) {
                continue;
            }
            let scaled = i128::from(weight) * i128::from(ratio.time())
                - i128::from(ratio.weight()) * i128::from(self.time(edge));
            if scaled + potential(from) - potential(to) < 0 {
                return Err(Fault::NegativeReducedWeight { edge });
            }
        }
        Ok(())
    }
}
