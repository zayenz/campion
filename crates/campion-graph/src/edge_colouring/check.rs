use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{EdgeId, Graph, NodeId};

/// A [`Graph`] as a model, to check edge colourings against. As
/// [the module](super#checking) says, it uses nothing of the algorithms.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `colours` gives each edge a colour, except a self-loop, which has
    /// none, that no two edges of one colour share a node, and that `colour_count` is the
    /// number of distinct colours.
    pub fn check_colouring(&self, colours: &[Option<u32>], colour_count: u32) -> Result<(), Violation> {
        if colours.len() != self.graph.edge_count() as usize {
            return Err(Violation::EntryCount {
                edges: self.graph.edge_count(),
                entries: colours.len(),
            });
        }
        let mut coloured_ends: Vec<(NodeId, u32, EdgeId)> = Vec::with_capacity(2 * colours.len());
        for (index, (&[first, second], &colour)) in self.graph.edges().iter().zip(colours).enumerate() {
            let edge = EdgeId::new(index as u32);
            match colour {
                Some(_) if first == second => return Err(Violation::ColouredSelfLoop { edge }),
                Some(colour) => coloured_ends.extend([(first, colour, edge), (second, colour, edge)]),
                None if first != second => return Err(Violation::Uncoloured { edge }),
                None => {}
            }
        }
        coloured_ends.sort_unstable();
        for pair in coloured_ends.windows(2) {
            let ((node, colour, first), (other_node, other_colour, second)) = (pair[0], pair[1]);
            if (node, colour) == (other_node, other_colour) {
                return Err(Violation::SameColour { node, first, second });
            }
        }
        let mut distinct: Vec<u32> = colours.iter().flatten().copied().collect();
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
}

/// The reason a claimed edge colouring does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The colouring does not have one entry per edge.
    EntryCount { edges: u32, entries: usize },
    /// This edge is not a self-loop and has no colour.
    Uncoloured { edge: EdgeId },
    /// This self-loop has a colour.
    ColouredSelfLoop { edge: EdgeId },
    /// These two edges meet at `node` and have the same colour.
    SameColour {
        node: NodeId,
        first: EdgeId,
        second: EdgeId,
    },
    /// The claimed colour count is not the number of distinct colours.
    WrongColourCount { claimed: u32, distinct: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { edges, entries } => write!(formatter, "{entries} entries do not match {edges} edges"),
            Self::Uncoloured { edge } => write!(formatter, "edge {} has no colour", edge.index()),
            Self::ColouredSelfLoop { edge } => write!(formatter, "self-loop {} has a colour", edge.index()),
            Self::SameColour { node, first, second } => write!(
                formatter,
                "edges {} and {} meet at node {} and have the same colour",
                first.index(),
                second.index(),
                node.index()
            ),
            Self::WrongColourCount { claimed, distinct } => {
                write!(
                    formatter,
                    "the colour count {claimed} is not the {distinct} distinct colours"
                )
            }
        }
    }
}

impl Error for Violation {}
