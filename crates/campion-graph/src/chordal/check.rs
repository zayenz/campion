use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{Graph, NodeId};

/// A [`Graph`] as a model, to check elimination orders, chordless cycles and independent
/// sets against. As [the module](super#checking) says, it uses nothing of the algorithm.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `order` holds every node of the graph once, and that the neighbours
    /// of each node after it in the order are joined to each other.
    ///
    /// It compares each node's later neighbours with the first of them only: each must be
    /// joined to that first neighbour. Working back from the end of the order, the first
    /// neighbour's own later neighbours are a clique by then, so this proves the rest a
    /// clique too.
    pub fn check_elimination_order(&self, order: &[NodeId]) -> Result<(), Violation> {
        let positions = self.positions(order)?;
        for &node in order {
            let later = || {
                self.distinct_neighbours(node)
                    .filter(|other| positions[other.index()] > positions[node.index()])
            };
            let Some(first) = later().min_by_key(|other| positions[other.index()]) else {
                continue;
            };
            if let Some(second) = later().find(|&other| other != first && !self.is_joined(first, other)) {
                return Err(Violation::NotSimplicial { node, first, second });
            }
        }
        Ok(())
    }

    /// Confirms that `cycle` holds four or more distinct nodes of the graph, that each is
    /// joined to the next and the last to the first, and that no other two are joined.
    pub fn check_chordless_cycle(&self, cycle: &[NodeId]) -> Result<(), Violation> {
        if cycle.len() < 4 {
            return Err(Violation::ShortCycle { length: cycle.len() });
        }
        let places = self.places(cycle)?;
        for (place, &node) in cycle.iter().enumerate() {
            let next = cycle[(place + 1) % cycle.len()];
            if !self.is_joined(node, next) {
                return Err(Violation::NotAdjacent {
                    first: node,
                    second: next,
                });
            }
            let is_beside = |other: usize| (place + 1) % cycle.len() == other || (other + 1) % cycle.len() == place;
            let chord = self
                .distinct_neighbours(node)
                .find(|other| places[other.index()].is_some_and(|other| !is_beside(other)));
            if let Some(other) = chord {
                return Err(Violation::Chord {
                    first: node,
                    second: other,
                });
            }
        }
        Ok(())
    }

    /// Confirms that `set` holds distinct nodes of the graph and that no edge other than
    /// a self-loop joins two of them.
    pub fn check_independent_set(&self, set: &[NodeId]) -> Result<(), Violation> {
        let places = self.places(set)?;
        for &node in set {
            if let Some(other) = self
                .distinct_neighbours(node)
                .find(|other| places[other.index()].is_some())
            {
                return Err(Violation::Joined {
                    first: node,
                    second: other,
                });
            }
        }
        Ok(())
    }

    /// Returns each node's place in `order`, which must hold every node once.
    fn positions(&self, order: &[NodeId]) -> Result<Vec<usize>, Violation> {
        if order.len() != self.graph.node_count() as usize {
            return Err(Violation::EntryCount {
                nodes: self.graph.node_count(),
                entries: order.len(),
            });
        }
        let places = self.places(order)?;
        Ok(places
            .into_iter()
            .map(|place| place.expect("distinct nodes, one per node of the graph, hold them all"))
            .collect())
    }

    /// Returns per node of the graph its place in `nodes`, which must be distinct nodes
    /// of the graph, or `None` if it is not there.
    fn places(&self, nodes: &[NodeId]) -> Result<Vec<Option<usize>>, Violation> {
        let mut places = vec![None; self.graph.node_count() as usize];
        for (place, &node) in nodes.iter().enumerate() {
            let entry = places.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if entry.is_some() {
                return Err(Violation::RepeatedNode { node });
            }
            *entry = Some(place);
        }
        Ok(places)
    }

    /// Returns the neighbours of `node` other than itself, each once.
    fn distinct_neighbours(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.graph
            .neighbours(node)
            .chunk_by(|first, second| first == second)
            .map(|run| run[0])
            .filter(move |&other| other != node)
    }

    fn is_joined(&self, first: NodeId, second: NodeId) -> bool {
        first != second && self.graph.neighbours(first).binary_search(&second).is_ok()
    }
}

/// The reason a claimed elimination order, chordless cycle or independent set does not
/// hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The order does not have one entry per node.
    EntryCount { nodes: u32, entries: usize },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice.
    RepeatedNode { node: NodeId },
    /// These two neighbours of `node`, both after it in the order, are not joined.
    NotSimplicial {
        node: NodeId,
        first: NodeId,
        second: NodeId,
    },
    /// The cycle has fewer than four nodes.
    ShortCycle { length: usize },
    /// These two nodes are next to each other in the cycle but not joined.
    NotAdjacent { first: NodeId, second: NodeId },
    /// An edge joins these two nodes of the cycle, which are not next to each other.
    Chord { first: NodeId, second: NodeId },
    /// An edge joins these two nodes of the independent set.
    Joined { first: NodeId, second: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { nodes, entries } => write!(formatter, "{entries} entries do not match {nodes} nodes"),
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice", node.index()),
            Self::NotSimplicial { node, first, second } => write!(
                formatter,
                "neighbours {} and {} after node {} are not adjacent",
                first.index(),
                second.index(),
                node.index()
            ),
            Self::ShortCycle { length } => write!(formatter, "a cycle of {length} nodes is too short to need a chord"),
            Self::NotAdjacent { first, second } => write!(
                formatter,
                "nodes {} and {} follow each other in the cycle but are not adjacent",
                first.index(),
                second.index()
            ),
            Self::Chord { first, second } => write!(
                formatter,
                "an edge joins nodes {} and {} of the cycle",
                first.index(),
                second.index()
            ),
            Self::Joined { first, second } => write!(
                formatter,
                "an edge joins nodes {} and {} of the independent set",
                first.index(),
                second.index()
            ),
        }
    }
}

impl Error for Violation {}
