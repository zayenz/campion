//! The Dijkstra cross-check of a query's answer.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, NodeId};

use crate::dijkstra::{self, NegativeWeight};
use crate::single_source::Instance;

/// Cross-checks an answer against a checked Dijkstra solve: `distance` must be the
/// distance from the instance's source to `target`, `None` if the target is unreachable,
/// and `path` a shortest path between them, as the
/// [module documentation](super#checking-and-evidence) describes.
///
/// This is a Dijkstra cross-check, not a certificate: each call repeats a full Dijkstra
/// solve. On `i64` a passed check still proves the answer, because the check confirms
/// Dijkstra's result before it compares. For evidence that a check confirms without a
/// search, call [`QueryWorkspace::search_evidence`](super::QueryWorkspace::search_evidence)
/// and then [`Instance::check_point_to_point`].
///
/// It runs [`dijkstra::shortest_paths`] and checks its result, then requires, in this
/// order:
///
/// 1. A target that is a node of the graph.
/// 2. The claimed distance equal to Dijkstra's.
/// 3. With `None`, an empty path.
/// 4. With a distance, edges of the graph with finite weights, each usable from the node
///    where the one before it ends, the first from the source. No node may repeat, the
///    source included, so the path is simple, and it must end at the target. Its weights,
///    added from zero in path order, must give the distance. A simple path has at most
///    n − 1 edges, so that sum stays within the range rule's bound.
///
/// It takes O((n + m) log m) time, the time of the solve.
pub fn check_query(
    instance: &Instance<'_, i64>,
    target: NodeId,
    distance: Option<i64>,
    path: &[EdgeId],
) -> Result<(), QueryViolation> {
    let network = instance.network();
    let nodes = network.node_count() as usize;
    if target.index() >= nodes {
        return Err(QueryViolation::UnknownTarget { target });
    }
    let paths = dijkstra::shortest_paths(instance)
        .map_err(|NegativeWeight { edge }| QueryViolation::NegativeWeight { edge })?;
    instance
        .check_shortest_paths(&paths.distances, &paths.parents)
        .expect("Dijkstra's algorithm is exact on i64, so its result passes its check");
    let expected = Some(paths.distances[target.index()]).filter(|&distance| distance != i64::MAX);
    if distance != expected {
        return Err(QueryViolation::WrongDistance { expected });
    }
    let Some(distance) = distance else {
        return if path.is_empty() {
            Ok(())
        } else {
            Err(QueryViolation::UnexpectedPath)
        };
    };

    let mut visited = vec![false; nodes];
    let mut node = instance.source();
    visited[node.index()] = true;
    let mut sum = 0;
    for &edge in path {
        let Some(&weight) = instance.weights().get(edge.index()) else {
            return Err(QueryViolation::UnknownEdge { edge });
        };
        node = match network.head_leaving(edge, node) {
            Some(head) if weight != i64::MAX => head,
            _ => return Err(QueryViolation::Disconnected { edge }),
        };
        if visited[node.index()] {
            return Err(QueryViolation::RepeatedNode { node });
        }
        visited[node.index()] = true;
        sum += weight;
    }
    if node != target {
        return Err(QueryViolation::Open { end: node });
    }
    if sum != distance {
        return Err(QueryViolation::PathWeight);
    }
    Ok(())
}

/// The reason a query's answer does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryViolation {
    /// The graph has no node `target`.
    UnknownTarget { target: NodeId },
    /// The weight of this edge is below zero, so Dijkstra's algorithm cannot confirm the
    /// distance.
    NegativeWeight { edge: EdgeId },
    /// The claimed distance is not the distance, which is `expected`, or `None` if the
    /// target is unreachable.
    WrongDistance { expected: Option<i64> },
    /// The target is unreachable, but the path has edges.
    UnexpectedPath,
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
}

impl Display for QueryViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTarget { target } => write!(formatter, "the graph has no target {}", target.index()),
            Self::NegativeWeight { edge } => write!(formatter, "edge {} has a negative weight", edge.index()),
            Self::WrongDistance {
                expected: Some(expected),
            } => write!(formatter, "the distance is {expected}"),
            Self::WrongDistance { expected: None } => write!(formatter, "the target is unreachable"),
            Self::UnexpectedPath => write!(formatter, "the target is unreachable, but the path has edges"),
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::Disconnected { edge } => {
                write!(formatter, "edge {} does not continue the path", edge.index())
            }
            Self::RepeatedNode { node } => write!(formatter, "the path visits node {} twice", node.index()),
            Self::Open { end } => write!(formatter, "the path ends at node {}, not the target", end.index()),
            Self::PathWeight => write!(formatter, "the weights of the path do not add up to the distance"),
        }
    }
}

impl Error for QueryViolation {}
