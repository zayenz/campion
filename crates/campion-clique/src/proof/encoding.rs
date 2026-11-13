//! The OPB encoding of a maximum clique instance, as the [module
//! documentation](super) describes. It reads the graph alone and shares nothing with
//! the solver.

use std::fmt::{self, Display, Formatter};
use std::io::{self, Write};

use campion_graph::{Graph, NodeId};
use campion_proof::{ConstraintId, Literal, OpbWriter};

/// The variable of a node, true when the clique holds it. Displayed as `x{node}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Variable(pub(super) NodeId);

impl Display for Variable {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "x{}", self.0.index())
    }
}

/// The model of a graph: one variable per node and one constraint per pair of nodes
/// that no edge joins, numbered from 1 in the order of the pairs.
pub(super) struct Encoding {
    /// Each node's distinct neighbours with higher ids, in ascending order.
    later_neighbours: Vec<Vec<NodeId>>,
    /// For each node u, the number of constraints of the pairs (w, v) with w < u.
    constraints_before: Vec<u64>,
    constraint_count: u64,
}

impl Encoding {
    pub(super) fn new(graph: &Graph) -> Self {
        let node_count = graph.node_count() as usize;
        let later_neighbours: Vec<Vec<NodeId>> = (0..node_count)
            .map(|index| {
                let node = NodeId::new(index as u32);
                // `neighbours` is sorted, so parallel edges are adjacent repeats.
                let mut later: Vec<NodeId> = graph
                    .neighbours(node)
                    .iter()
                    .copied()
                    .filter(|&neighbour| neighbour > node)
                    .collect();
                later.dedup();
                later
            })
            .collect();
        let mut constraints_before = Vec::with_capacity(node_count);
        let mut constraint_count = 0;
        for (index, later) in later_neighbours.iter().enumerate() {
            constraints_before.push(constraint_count);
            let later_nodes = node_count - index - 1;
            constraint_count += (later_nodes - later.len()) as u64;
        }
        Self {
            later_neighbours,
            constraints_before,
            constraint_count,
        }
    }

    pub(super) fn node_count(&self) -> u32 {
        self.later_neighbours.len() as u32
    }

    pub(super) fn constraint_count(&self) -> u64 {
        self.constraint_count
    }

    /// Returns the constraint `~x{first} + ~x{second} >= 1` of two nodes that no edge
    /// joins, in either order.
    ///
    /// # Panics
    ///
    /// Panics if the nodes are equal or adjacent, which have no such constraint.
    pub(super) fn non_edge(&self, first: NodeId, second: NodeId) -> ConstraintId {
        assert_ne!(first, second, "a node has no non-edge with itself");
        let (low, high) = (first.min(second), first.max(second));
        let Err(neighbours_between) = self.later_neighbours[low.index()].binary_search(&high) else {
            panic!(
                "nodes {} and {} are adjacent, so they have no non-edge",
                low.index(),
                high.index()
            );
        };
        let nodes_between = (high.index() - low.index() - 1) as u64;
        let non_neighbours_between = nodes_between - neighbours_between as u64;
        ConstraintId::new(self.constraints_before[low.index()] + non_neighbours_between + 1)
    }

    /// Writes the model to `out`.
    pub(super) fn write(&self, out: impl Write) -> io::Result<()> {
        let objective = (0..self.node_count()).map(|index| (-1, Literal::positive(Variable(NodeId::new(index)))));
        let mut opb = OpbWriter::new(
            out,
            self.node_count() as usize,
            self.constraint_count as usize,
            objective,
            0,
        )?;
        for (low, later) in self.later_neighbours.iter().enumerate() {
            let mut later = later.iter().peekable();
            for high in low + 1..self.later_neighbours.len() {
                let high = NodeId::new(high as u32);
                if later.next_if_eq(&&high).is_some() {
                    continue;
                }
                let low = NodeId::new(low as u32);
                opb.at_least([low, high].map(|node| (1, Literal::negative(Variable(node)))), 1)?;
            }
        }
        opb.finish()?;
        Ok(())
    }
}
