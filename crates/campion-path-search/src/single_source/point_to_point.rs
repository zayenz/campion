use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_graph::{EdgeId, NodeId};

use super::Instance;

/// The evidence for an answer between two nodes, which
/// [`Instance::check_point_to_point`] confirms, as
/// [the module documentation](super#point-to-point-answers) describes. Each vector is
/// indexed by [`NodeId`].
///
/// [`AStarWorkspace::write_evidence`](crate::astar::AStarWorkspace::write_evidence),
/// [`BidirectionalWorkspace::write_evidence`](crate::bidirectional::BidirectionalWorkspace::write_evidence)
/// and [`QueryWorkspace::search_evidence`](crate::contraction_hierarchy::QueryWorkspace::search_evidence)
/// overwrite one in place. Once it has held evidence of the same kind for at least as
/// many nodes, such a write allocates nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PointToPointEvidence {
    /// One value per node, for a finite distance: the target's value minus the source's
    /// is the distance, and no arc of finite weight leads to a node whose value is above
    /// its tail's value plus the weight.
    Potential(Vec<i64>),
    /// One flag per node, for an unreachable target, true for the nodes of a set that
    /// holds the source but not the target and that no arc of finite weight leaves.
    UnreachableSet(Vec<bool>),
}

/// An empty potential, which holds no buffer yet.
impl Default for PointToPointEvidence {
    fn default() -> Self {
        Self::Potential(Vec::new())
    }
}

impl PointToPointEvidence {
    /// Replaces the evidence with a potential of `values`, reusing the buffer of a
    /// potential it holds.
    pub(crate) fn write_potential(&mut self, values: impl Iterator<Item = i64>) {
        let mut buffer = match std::mem::take(self) {
            Self::Potential(buffer) => buffer,
            Self::UnreachableSet(_) => Vec::new(),
        };
        buffer.clear();
        buffer.extend(values);
        *self = Self::Potential(buffer);
    }

    /// Replaces the evidence with an unreachable set of `members`, reusing the buffer of
    /// an unreachable set it holds.
    pub(crate) fn write_unreachable_set(&mut self, members: impl Iterator<Item = bool>) {
        let mut buffer = match std::mem::take(self) {
            Self::UnreachableSet(buffer) => buffer,
            Self::Potential(_) => Vec::new(),
        };
        buffer.clear();
        buffer.extend(members);
        *self = Self::UnreachableSet(buffer);
    }
}

impl Instance<'_, i64> {
    /// Checks an answer between the instance's source and `target`: a distance, `None`
    /// if the target is unreachable, a path and the evidence for them. It requires the
    /// conditions of [the module documentation](super#point-to-point-answers), in that
    /// order, which prove the answer on any weights. It runs no search and trusts nothing
    /// from the algorithm that gave the answer. It takes O(n + m) time.
    pub fn check_point_to_point(
        &self,
        target: NodeId,
        distance: Option<i64>,
        path: &[EdgeId],
        evidence: &PointToPointEvidence,
    ) -> Result<(), PointToPointViolation> {
        if target.index() >= self.network().node_count() as usize {
            return Err(PointToPointViolation::UnknownTarget { target });
        }
        match (distance, evidence) {
            (Some(distance), PointToPointEvidence::Potential(potential)) => {
                self.confirm_path(target, distance, path)?;
                self.confirm_potential(target, distance, potential)
            }
            (None, PointToPointEvidence::UnreachableSet(members)) => {
                if !path.is_empty() {
                    return Err(PointToPointViolation::UnexpectedPath);
                }
                self.confirm_unreachable_set(target, members)
            }
            (Some(_), PointToPointEvidence::UnreachableSet(_)) => Err(PointToPointViolation::NoPotential),
            (None, PointToPointEvidence::Potential(_)) => Err(PointToPointViolation::NoUnreachableSet),
        }
    }

    /// Confirms that `path` is a simple path of edges of finite weight from the source to
    /// `target` whose weights add up to `distance`.
    fn confirm_path(&self, target: NodeId, distance: i64, path: &[EdgeId]) -> Result<(), PointToPointViolation> {
        let network = self.network();
        let mut is_visited = vec![false; network.node_count() as usize];
        let mut node = self.source();
        is_visited[node.index()] = true;
        let mut sum = 0_i128;
        for &edge in path {
            let Some(&weight) = self.weights().get(edge.index()) else {
                return Err(PointToPointViolation::UnknownEdge { edge });
            };
            node = match network.head_leaving(edge, node) {
                Some(head) if weight != i64::MAX => head,
                _ => return Err(PointToPointViolation::Disconnected { edge }),
            };
            if is_visited[node.index()] {
                return Err(PointToPointViolation::RepeatedNode { node });
            }
            is_visited[node.index()] = true;
            sum += i128::from(weight);
        }
        if node != target {
            return Err(PointToPointViolation::Open { end: node });
        }
        if sum != i128::from(distance) {
            return Err(PointToPointViolation::PathWeight);
        }
        Ok(())
    }

    /// Confirms that `potential` has one value per node, that the target's value minus
    /// the source's is `distance`, and that no arc of finite weight leads to a node whose
    /// value is above its tail's value plus the weight.
    fn confirm_potential(&self, target: NodeId, distance: i64, potential: &[i64]) -> Result<(), PointToPointViolation> {
        let nodes = self.network().node_count();
        if potential.len() != nodes as usize {
            return Err(PointToPointViolation::PotentialCount {
                nodes,
                values: potential.len(),
            });
        }
        let value = |node: NodeId| i128::from(potential[node.index()]);
        if value(target) - value(self.source()) != i128::from(distance) {
            return Err(PointToPointViolation::PotentialDifference);
        }
        let rises_above_weight = |tail, head, weight| value(head) - value(tail) > i128::from(weight);
        match self.first_edge_with_arc(rises_above_weight) {
            Some(edge) => Err(PointToPointViolation::ShorterArc { edge }),
            None => Ok(()),
        }
    }

    /// Confirms that `members` has one flag per node, holds the source but not `target`,
    /// and that no arc of finite weight leaves it.
    fn confirm_unreachable_set(&self, target: NodeId, members: &[bool]) -> Result<(), PointToPointViolation> {
        let nodes = self.network().node_count();
        if members.len() != nodes as usize {
            return Err(PointToPointViolation::SetCount {
                nodes,
                flags: members.len(),
            });
        }
        if !members[self.source().index()] {
            return Err(PointToPointViolation::SourceOutsideSet);
        }
        if members[target.index()] {
            return Err(PointToPointViolation::TargetInSet);
        }
        let leaves_set = |tail: NodeId, head: NodeId, _| members[tail.index()] && !members[head.index()];
        match self.first_edge_with_arc(leaves_set) {
            Some(edge) => Err(PointToPointViolation::LeavingArc { edge }),
            None => Ok(()),
        }
    }

    /// Returns the first edge of finite weight, by edge id, with an arc for which
    /// `holds(tail, head, weight)` is true. An undirected edge has an arc each way.
    fn first_edge_with_arc(&self, holds: impl Fn(NodeId, NodeId, i64) -> bool) -> Option<EdgeId> {
        let network = self.network();
        zip(network.edges(), self.weights())
            .position(|(&[first, second], &weight)| {
                weight != i64::MAX
                    && (holds(first, second, weight) || (!network.is_directed() && holds(second, first, weight)))
            })
            .map(|position| EdgeId::new(position as u32))
    }
}

/// The reason an answer between two nodes does not hold for an [`Instance`], by
/// [`Instance::check_point_to_point`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointToPointViolation {
    /// The graph has no node `target`.
    UnknownTarget { target: NodeId },
    /// The answer has a distance, but the evidence is not a potential.
    NoPotential,
    /// The answer has no distance, but the evidence is not an unreachable set.
    NoUnreachableSet,
    /// The graph has no edge `edge`.
    UnknownEdge { edge: EdgeId },
    /// This edge does not leave the node where the path so far ends, or its weight is
    /// infinite.
    Disconnected { edge: EdgeId },
    /// The path visits this node a second time.
    RepeatedNode { node: NodeId },
    /// The path ends at `end` rather than at the target.
    Open { end: NodeId },
    /// The weights of the path do not add up to the distance.
    PathWeight,
    /// A potential needs one value per node.
    PotentialCount { nodes: u32, values: usize },
    /// The target's value minus the source's is not the distance.
    PotentialDifference,
    /// This edge has an arc of finite weight to a node whose value is above its tail's
    /// value plus the weight, so it could give a shorter path.
    ShorterArc { edge: EdgeId },
    /// The target is unreachable, but the path has edges.
    UnexpectedPath,
    /// An unreachable set needs one flag per node.
    SetCount { nodes: u32, flags: usize },
    /// The unreachable set does not hold the source.
    SourceOutsideSet,
    /// The unreachable set holds the target.
    TargetInSet,
    /// This edge has an arc of finite weight from a node in the unreachable set to one
    /// outside it.
    LeavingArc { edge: EdgeId },
}

impl Display for PointToPointViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTarget { target } => write!(formatter, "the graph has no target {}", target.index()),
            Self::NoPotential => write!(formatter, "the answer has a distance but no potential"),
            Self::NoUnreachableSet => write!(formatter, "the target is unreachable but has no unreachable set"),
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::Disconnected { edge } => {
                write!(formatter, "edge {} does not continue the path", edge.index())
            }
            Self::RepeatedNode { node } => write!(formatter, "the path visits node {} twice", node.index()),
            Self::Open { end } => write!(formatter, "the path ends at node {}, not the target", end.index()),
            Self::PathWeight => write!(formatter, "the weights of the path do not add up to the distance"),
            Self::PotentialCount { nodes, values } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes but the potential {values} values"
                )
            }
            Self::PotentialDifference => {
                write!(
                    formatter,
                    "the potential of the target minus the source is not the distance"
                )
            }
            Self::ShorterArc { edge } => {
                write!(
                    formatter,
                    "edge {} rises above its weight in the potential",
                    edge.index()
                )
            }
            Self::UnexpectedPath => write!(formatter, "the target is unreachable, but the path has edges"),
            Self::SetCount { nodes, flags } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes but the unreachable set {flags} flags"
                )
            }
            Self::SourceOutsideSet => write!(formatter, "the unreachable set does not hold the source"),
            Self::TargetInSet => write!(formatter, "the unreachable set holds the target"),
            Self::LeavingArc { edge } => write!(formatter, "edge {} leaves the unreachable set", edge.index()),
        }
    }
}

impl Error for PointToPointViolation {}
