use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::{Instance, Obstruction};
use crate::{ArcId, NodeId, UnionFind};

impl Instance {
    /// Checks that `trail` takes each edge exactly once and that each arc starts where the
    /// one before it ends, by the conditions of [the module](super#checking).
    pub fn check_trail(&self, trail: &[ArcId]) -> Result<(), Violation> {
        let edges = self.edges();
        let mut is_used = vec![false; edges.len()];
        let mut previous_end = None;
        for (position, &arc) in trail.iter().enumerate() {
            let edge = arc.edge().index();
            if edge >= edges.len() {
                return Err(Violation::UnknownArc { position });
            }
            if matches!(self, Self::Directed(_)) && !arc.is_forward() {
                return Err(Violation::BackwardArc { position });
            }
            if is_used[edge] {
                return Err(Violation::RepeatedEdge { position });
            }
            is_used[edge] = true;
            let [tail, head] = arc_ends(edges[edge], arc);
            if previous_end.is_some_and(|end| end != tail) {
                return Err(Violation::Gap { position });
            }
            previous_end = Some(head);
        }
        match is_used.iter().position(|&used| !used) {
            Some(edge) => Err(Violation::MissingEdge { edge }),
            None => Ok(()),
        }
    }

    /// Checks that `circuit` is a trail, as [`check_trail`](Self::check_trail) does, that
    /// ends where it starts.
    pub fn check_circuit(&self, circuit: &[ArcId]) -> Result<(), Violation> {
        self.check_trail(circuit)?;
        let (Some(&first), Some(&last)) = (circuit.first(), circuit.last()) else {
            return Ok(());
        };
        let edges = self.edges();
        let [start, _] = arc_ends(edges[first.edge().index()], first);
        let [_, end] = arc_ends(edges[last.edge().index()], last);
        if start == end { Ok(()) } else { Err(Violation::Open) }
    }

    /// Checks that `obstruction` rules out every Euler trail, by the conditions of
    /// [the module](super#checking).
    pub fn check_obstruction(&self, obstruction: &Obstruction) -> Result<(), Violation> {
        match obstruction {
            Obstruction::Unbalanced(nodes) => self.check_unbalanced(nodes),
            Obstruction::Disconnected(nodes) => self.check_disconnected(*nodes),
        }
    }

    fn check_unbalanced(&self, nodes: &[NodeId]) -> Result<(), Violation> {
        let imbalances = self.imbalances_from_edges();
        let mut is_listed = vec![false; imbalances.len()];
        let mut total = 0;
        for &node in nodes {
            let imbalance = *imbalances.get(node.index()).ok_or(Violation::UnknownNode { node })?;
            if std::mem::replace(&mut is_listed[node.index()], true) {
                return Err(Violation::RepeatedNode { node });
            }
            if imbalance == 0 {
                return Err(Violation::BalancedNode { node });
            }
            total += imbalance;
        }
        if total > 2 {
            Ok(())
        } else {
            Err(Violation::SmallImbalance { total })
        }
    }

    /// Returns each node's imbalance, counted from the edge list: its degree modulo two in
    /// a graph, and the difference between its out- and in-degree in a digraph.
    fn imbalances_from_edges(&self) -> Vec<u64> {
        let node_count = self.node_count() as usize;
        match self {
            Self::Undirected(_) => {
                let mut is_odd = vec![false; node_count];
                for &[first, second] in self.edges() {
                    is_odd[first.index()] ^= true;
                    is_odd[second.index()] ^= true;
                }
                is_odd.into_iter().map(u64::from).collect()
            }
            Self::Directed(_) => {
                let mut surplus = vec![0_i64; node_count];
                for &[tail, head] in self.edges() {
                    surplus[tail.index()] += 1;
                    surplus[head.index()] -= 1;
                }
                surplus.into_iter().map(i64::unsigned_abs).collect()
            }
        }
    }

    fn check_disconnected(&self, nodes: [NodeId; 2]) -> Result<(), Violation> {
        let node_count = self.node_count();
        if let Some(&node) = nodes.iter().find(|node| node.index() >= node_count as usize) {
            return Err(Violation::UnknownNode { node });
        }
        let mut has_edge = vec![false; node_count as usize];
        let mut components = UnionFind::new(node_count);
        for &[first, second] in self.edges() {
            has_edge[first.index()] = true;
            has_edge[second.index()] = true;
            components.union(first, second);
        }
        if let Some(&node) = nodes.iter().find(|node| !has_edge[node.index()]) {
            return Err(Violation::NoEdge { node });
        }
        let [first, second] = nodes;
        if components.find(first) == components.find(second) {
            return Err(Violation::Connected);
        }
        Ok(())
    }
}

/// Returns the node where `arc` of the edge with `ends` starts and the node where it ends.
fn arc_ends(ends: [NodeId; 2], arc: ArcId) -> [NodeId; 2] {
    let [first, second] = ends;
    if arc.is_forward() {
        [first, second]
    } else {
        [second, first]
    }
}

/// The reason a claimed trail, circuit or [`Obstruction`] is refused. Positions and edges
/// are counted from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The arc at `position` belongs to no edge of the graph.
    UnknownArc { position: usize },
    /// The arc at `position` runs against its edge in a digraph.
    BackwardArc { position: usize },
    /// The arc at `position` traverses an edge that an earlier arc traversed.
    RepeatedEdge { position: usize },
    /// The arc at `position` does not start where the arc before it ends.
    Gap { position: usize },
    /// No arc traverses `edge`.
    MissingEdge { edge: usize },
    /// The circuit does not end where it starts.
    Open,
    /// The obstruction names `node`, which the graph does not have.
    UnknownNode { node: NodeId },
    /// The obstruction names `node` twice.
    RepeatedNode { node: NodeId },
    /// The obstruction names `node` as unbalanced, but it is balanced.
    BalancedNode { node: NodeId },
    /// The named nodes are out of balance by `total` in all, which a trail allows.
    SmallImbalance { total: u64 },
    /// The obstruction names `node` as having an edge, but it has none.
    NoEdge { node: NodeId },
    /// A chain of edges joins the two nodes of the obstruction.
    Connected,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownArc { position } => write!(formatter, "the arc at {position} belongs to no edge"),
            Self::BackwardArc { position } => {
                write!(formatter, "the arc at {position} runs against its directed edge")
            }
            Self::RepeatedEdge { position } => {
                write!(formatter, "the arc at {position} traverses an edge a second time")
            }
            Self::Gap { position } => {
                write!(
                    formatter,
                    "the arc at {position} does not start where the one before ends"
                )
            }
            Self::MissingEdge { edge } => write!(formatter, "no arc traverses edge {edge}"),
            Self::Open => write!(formatter, "the circuit does not end where it starts"),
            Self::UnknownNode { node } => write!(formatter, "node {} is not in the graph", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} is named twice", node.index()),
            Self::BalancedNode { node } => write!(formatter, "node {} is balanced", node.index()),
            Self::SmallImbalance { total } => {
                write!(formatter, "an imbalance of {total} in all allows a trail")
            }
            Self::NoEdge { node } => write!(formatter, "node {} has no edge", node.index()),
            Self::Connected => write!(formatter, "a chain of edges joins the two nodes"),
        }
    }
}

impl Error for Violation {}
