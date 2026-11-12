use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::simple_neighbours;
use crate::{Graph, NodeId};

/// A [`Graph`] as a model, to check the results of [`degeneracy`](super) against. As
/// [the module](super#checking) says, it uses nothing of the peeling.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `core_numbers` are the core number of each node, that `order` is a
    /// degeneracy order in which they never fall, and that `degeneracy` is the largest
    /// of them, or zero for a graph with no nodes, as [the module](super#checking) proves.
    pub fn check_decomposition(
        &self,
        core_numbers: &[u32],
        order: &[NodeId],
        degeneracy: u32,
    ) -> Result<(), Violation> {
        self.confirm_entry_per_node(core_numbers.len())?;
        self.confirm_entry_per_node(order.len())?;
        self.confirm_enough_neighbours(core_numbers)?;
        let positions = self.positions(order)?;
        self.confirm_peeling_order(core_numbers, order, &positions)?;
        let largest = core_numbers.iter().copied().max().unwrap_or(0);
        if degeneracy != largest {
            return Err(Violation::WrongDegeneracy {
                claimed: degeneracy,
                largest,
            });
        }
        Ok(())
    }

    fn confirm_entry_per_node(&self, entries: usize) -> Result<(), Violation> {
        if entries != self.graph.node_count() as usize {
            return Err(Violation::EntryCount {
                nodes: self.graph.node_count(),
                entries,
            });
        }
        Ok(())
    }

    /// Confirms that each node has at least its core number of neighbours whose core
    /// numbers are no lower, so that no core number is too high.
    fn confirm_enough_neighbours(&self, core_numbers: &[u32]) -> Result<(), Violation> {
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            let core_number = core_numbers[node.index()];
            let no_lower = simple_neighbours(self.graph, node)
                .filter(|neighbour| core_numbers[neighbour.index()] >= core_number)
                .count();
            if no_lower < core_number as usize {
                return Err(Violation::TooFewNeighbours { node });
            }
        }
        Ok(())
    }

    /// Returns each node's position in `order`, if it holds every node once.
    fn positions(&self, order: &[NodeId]) -> Result<Vec<usize>, Violation> {
        let mut positions = vec![None; order.len()];
        for (position, &node) in order.iter().enumerate() {
            let slot = positions.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if slot.replace(position).is_some() {
                return Err(Violation::RepeatedNode { node });
            }
        }
        Ok(positions
            .into_iter()
            .map(|position| position.expect("every node has a distinct one of as many positions"))
            .collect())
    }

    /// Confirms that core numbers never fall along `order` and that each node has at
    /// most its core number of neighbours after it, so that no core number is too low.
    fn confirm_peeling_order(
        &self,
        core_numbers: &[u32],
        order: &[NodeId],
        positions: &[usize],
    ) -> Result<(), Violation> {
        for (position, &node) in order.iter().enumerate() {
            let core_number = core_numbers[node.index()];
            if position > 0 && core_numbers[order[position - 1].index()] > core_number {
                return Err(Violation::FallingCoreNumber { node });
            }
            let later = simple_neighbours(self.graph, node)
                .filter(|neighbour| positions[neighbour.index()] > position)
                .count();
            if later > core_number as usize {
                return Err(Violation::TooManyLaterNeighbours { node });
            }
        }
        Ok(())
    }
}

/// The reason a claimed decomposition does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The core numbers or the order do not have one entry per node.
    EntryCount { nodes: u32, entries: usize },
    /// This node has fewer neighbours with a core number no lower than its own than its
    /// core number, which is so too high.
    TooFewNeighbours { node: NodeId },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice in the order.
    RepeatedNode { node: NodeId },
    /// This node's core number is lower than that of the node before it in the order.
    FallingCoreNumber { node: NodeId },
    /// This node has more neighbours after it in the order than its core number.
    TooManyLaterNeighbours { node: NodeId },
    /// The claimed degeneracy is not the largest core number.
    WrongDegeneracy { claimed: u32, largest: u32 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { nodes, entries } => write!(formatter, "{entries} entries do not match {nodes} nodes"),
            Self::TooFewNeighbours { node } => {
                write!(formatter, "the core number of node {} is too high", node.index())
            }
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice", node.index()),
            Self::FallingCoreNumber { node } => {
                write!(
                    formatter,
                    "the core number of node {} falls along the order",
                    node.index()
                )
            }
            Self::TooManyLaterNeighbours { node } => {
                write!(
                    formatter,
                    "node {} has more neighbours after it than its core number",
                    node.index()
                )
            }
            Self::WrongDegeneracy { claimed, largest } => {
                write!(
                    formatter,
                    "the degeneracy {claimed} is not the largest core number {largest}"
                )
            }
        }
    }
}

impl Error for Violation {}
