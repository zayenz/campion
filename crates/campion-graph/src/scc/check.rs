use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use crate::{ArcId, Digraph, EdgeId, NodeId};

/// A whole [`Digraph`] as a model, to check the results of [`scc`](super) against. As
/// [the module](super#checking) says, it uses nothing of the search.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Digraph,
}

/// Confirms that a labelling is the strongly connected components of the graph, numbered
/// as [the module](super#numbering) says, and returns the number of components.
impl SolutionChecker for Instance<'_> {
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, labels: &Vec<u32>) -> Result<i64, Violation> {
        self.confirm_entry_per_node(labels.len())?;
        let count = self.count_labels(labels)?;
        self.confirm_never_falls(|node| labels[node.index()])?;
        self.confirm_strongly_connected(labels, count)?;
        Ok(i64::from(count))
    }
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Digraph) -> Self {
        Self { graph }
    }

    /// Confirms that `order` holds every node once and runs every edge forward. A
    /// self-loop is [inert](super#self-loops-and-parallel-edges), so it needs nothing.
    pub fn check_topological_order(&self, order: &[NodeId]) -> Result<(), Violation> {
        self.confirm_entry_per_node(order.len())?;
        let mut positions = vec![None; order.len()];
        for (position, &node) in order.iter().enumerate() {
            let slot = positions.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if slot.replace(position).is_some() {
                return Err(Violation::RepeatedNode { node });
            }
        }
        self.confirm_never_falls(|node| positions[node.index()])
    }

    /// Confirms that `arcs` are the forward arcs of a closed walk with no repeated node
    /// and at least two edges, which no topological order can run forward.
    pub fn check_cycle(&self, arcs: &[ArcId]) -> Result<(), Violation> {
        let (Some(&first), Some(&last)) = (arcs.first(), arcs.last()) else {
            return Err(Violation::EmptyCycle);
        };
        for &arc in arcs {
            if arc.edge().index() >= self.graph.edge_count() as usize {
                return Err(Violation::UnknownArc { arc });
            }
            if !arc.is_forward() {
                return Err(Violation::BackwardArc { arc });
            }
        }
        if arcs.len() == 1 {
            return Err(Violation::SingleArc { arc: first });
        }
        let mut passed = vec![false; self.graph.node_count() as usize];
        let mut end = self.graph.head(last);
        for &arc in arcs {
            let start = self.graph.head(arc.rev());
            if start != end {
                return Err(Violation::BrokenCycle { arc });
            }
            if passed[start.index()] {
                return Err(Violation::RepeatedNode { node: start });
            }
            passed[start.index()] = true;
            end = self.graph.head(arc);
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

    /// Returns how many labels there are, if they are exactly the numbers from zero up.
    fn count_labels(&self, labels: &[u32]) -> Result<u32, Violation> {
        let mut used = vec![false; labels.len()];
        for (node, &label) in (0..self.graph.node_count()).map(NodeId::new).zip(labels) {
            *used.get_mut(label as usize).ok_or(Violation::LabelTooHigh { node })? = true;
        }
        let count = used.iter().rposition(|&is_used| is_used).map_or(0, |last| last + 1);
        match used[..count].iter().position(|&is_used| !is_used) {
            Some(label) => Err(Violation::UnusedLabel { label: label as u32 }),
            None => Ok(count as u32),
        }
    }

    /// Confirms that no edge's source ranks above its target. A self-loop cannot.
    fn confirm_never_falls<R: Ord>(&self, rank: impl Fn(NodeId) -> R) -> Result<(), Violation> {
        let falls = |[source, target]: &[NodeId; 2]| rank(*source) > rank(*target);
        match self.graph.edges().iter().position(falls) {
            Some(position) => Err(Violation::BackwardEdge {
                edge: EdgeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    /// Confirms that the first node of each label reaches all the others, and that all
    /// the others reach it, without leaving the label.
    fn confirm_strongly_connected(&self, labels: &[u32], count: u32) -> Result<(), Violation> {
        let mut roots = vec![None; count as usize];
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            roots[labels[node.index()] as usize].get_or_insert(node);
        }
        let roots: Vec<NodeId> = roots.into_iter().flatten().collect();
        let graph = self.graph;
        self.confirm_all_reached(labels, &roots, |node| graph.out_arcs(node))?;
        self.confirm_all_reached(labels, &roots, |node| graph.in_arcs(node))
    }

    /// Spreads from `roots` along `arcs`, staying within each label.
    fn confirm_all_reached<'g>(
        &self,
        labels: &[u32],
        roots: &[NodeId],
        arcs: impl Fn(NodeId) -> &'g [ArcId],
    ) -> Result<(), Violation> {
        let mut is_reached = vec![false; labels.len()];
        let mut pending = roots.to_vec();
        for root in roots {
            is_reached[root.index()] = true;
        }
        while let Some(node) = pending.pop() {
            for &arc in arcs(node) {
                let head = self.graph.head(arc);
                if labels[head.index()] == labels[node.index()] && !is_reached[head.index()] {
                    is_reached[head.index()] = true;
                    pending.push(head);
                }
            }
        }
        match is_reached.iter().position(|&reached| !reached) {
            Some(index) => Err(Violation::NotStronglyConnected {
                node: NodeId::new(index as u32),
            }),
            None => Ok(()),
        }
    }
}

/// The reason a claimed result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// A labelling or an order does not have one entry per node.
    EntryCount { nodes: u32, entries: usize },
    /// This node's label is not below the node count, so some label below it has no node.
    LabelTooHigh { node: NodeId },
    /// No node has this label, though a higher label is in use.
    UnusedLabel { label: u32 },
    /// This edge runs from a higher label to a lower one, or backward through an order.
    BackwardEdge { edge: EdgeId },
    /// This node and the first of its label do not reach each other inside the label.
    NotStronglyConnected { node: NodeId },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// This node appears twice in an order or a cycle.
    RepeatedNode { node: NodeId },
    /// A cycle needs at least one arc.
    EmptyCycle,
    /// The graph has no such arc.
    UnknownArc { arc: ArcId },
    /// This arc points against its edge, which no path may follow.
    BackwardArc { arc: ArcId },
    /// A cycle of one arc is a self-loop or does not close. Neither proves anything,
    /// because self-loops are inert.
    SingleArc { arc: ArcId },
    /// This arc does not start where the one before it in the cycle ends.
    BrokenCycle { arc: ArcId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { nodes, entries } => write!(formatter, "{entries} entries do not match {nodes} nodes"),
            Self::LabelTooHigh { node } => write!(formatter, "the label of node {} is too high", node.index()),
            Self::UnusedLabel { label } => write!(formatter, "no node has the label {label}"),
            Self::BackwardEdge { edge } => write!(formatter, "edge {} runs backward", edge.index()),
            Self::NotStronglyConnected { node } => {
                write!(
                    formatter,
                    "node {} is not strongly connected to its label",
                    node.index()
                )
            }
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice", node.index()),
            Self::EmptyCycle => write!(formatter, "the cycle has no arcs"),
            Self::UnknownArc { arc } => write!(formatter, "the graph has no arc {}", arc.index()),
            Self::BackwardArc { arc } => write!(formatter, "arc {} points against its edge", arc.index()),
            Self::SingleArc { arc } => write!(formatter, "arc {} alone is no cycle", arc.index()),
            Self::BrokenCycle { arc } => write!(formatter, "arc {} does not continue the cycle", arc.index()),
        }
    }
}

impl Error for Violation {}
