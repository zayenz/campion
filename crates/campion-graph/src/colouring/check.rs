use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{Graph, NodeId};

/// A [`Graph`] as a model, to check colourings and cliques against. As
/// [the module](super#checking) says, it uses nothing of the heuristics.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `colours` gives each node a colour, that no edge other than a
    /// self-loop joins two nodes of one colour, and that `colour_count` is the number of
    /// distinct colours.
    pub fn check_colouring(&self, colours: &[u32], colour_count: u32) -> Result<(), Violation> {
        if colours.len() != self.graph.node_count() as usize {
            return Err(Violation::EntryCount {
                nodes: self.graph.node_count(),
                entries: colours.len(),
            });
        }
        for &[first, second] in self.graph.edges() {
            if first != second && colours[first.index()] == colours[second.index()] {
                return Err(Violation::SameColour { first, second });
            }
        }
        let mut distinct = colours.to_vec();
        distinct.sort_unstable();
        distinct.dedup();
        if distinct.len() != colour_count as usize {
            return Err(Violation::WrongColourCount {
                claimed: colour_count,
                distinct: distinct.len(),
            });
        }
        Ok(())
    }

    /// Confirms that `clique` holds distinct nodes of the graph and that an edge joins
    /// every pair of them.
    pub fn check_clique(&self, clique: &[NodeId]) -> Result<(), Violation> {
        let mut members = vec![false; self.graph.node_count() as usize];
        for &node in clique {
            let member = members.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if *member {
                return Err(Violation::RepeatedNode { node });
            }
            *member = true;
        }
        for (position, &first) in clique.iter().enumerate() {
            let neighbours = self.graph.neighbours(first);
            for &second in &clique[position + 1..] {
                if neighbours.binary_search(&second).is_err() {
                    return Err(Violation::NotAdjacent { first, second });
                }
            }
        }
        Ok(())
    }
}

/// The reason a claimed colouring or clique does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The colouring does not have one colour per node.
    EntryCount { nodes: u32, entries: usize },
    /// An edge joins these two nodes, which have the same colour.
    SameColour { first: NodeId, second: NodeId },
    /// The claimed colour count is not the number of distinct colours.
    WrongColourCount { claimed: u32, distinct: usize },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice in the clique.
    RepeatedNode { node: NodeId },
    /// No edge joins these two nodes of the clique.
    NotAdjacent { first: NodeId, second: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { nodes, entries } => write!(formatter, "{entries} colours do not match {nodes} nodes"),
            Self::SameColour { first, second } => write!(
                formatter,
                "adjacent nodes {} and {} have the same colour",
                first.index(),
                second.index()
            ),
            Self::WrongColourCount { claimed, distinct } => {
                write!(
                    formatter,
                    "the colour count {claimed} is not the {distinct} distinct colours"
                )
            }
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice in the clique", node.index()),
            Self::NotAdjacent { first, second } => write!(
                formatter,
                "nodes {} and {} of the clique are not adjacent",
                first.index(),
                second.index()
            ),
        }
    }
}

impl Error for Violation {}
