use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, SolutionChecker};
use campion_graph::{EdgeId, NodeId};

use super::{Instance, ShortestPaths, distance_sum};

/// Confirms that a result holds the shortest paths of the instance, as
/// [`Instance::check_shortest_paths`] does, and returns its [`distance_sum`].
impl<C: Cost> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = ShortestPaths<C>;
    type Violation = Violation;

    fn recompute_cost(&self, paths: &ShortestPaths<C>) -> Result<C, Violation> {
        self.check_shortest_paths(&paths.distances, &paths.parents)?;
        distance_sum(&paths.distances).ok_or(Violation::SumOverflow)
    }
}

impl<C: Cost> Instance<'_, C> {
    /// Checks that `distances` are the shortest distances from the source and that
    /// `parents` trace shortest paths, both indexed by [`NodeId`]. The
    /// [module documentation](super#checking) gives the conditions and says why they
    /// suffice. On `i64` this is a proof. On `f64` it proves that the distances are the
    /// least path sums in the arithmetic of `f64`, and it proves them exact only when the
    /// weights and the distances are integers and L + W is at most 2⁵³.
    pub fn check_shortest_paths(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        self.confirm_lengths(distances, parents)?;
        self.confirm_range(distances)?;
        self.confirm_source(distances, parents)?;
        self.confirm_feasible(distances)?;
        self.confirm_tight_parents(distances, parents)?;
        self.confirm_acyclic(distances, parents)
    }

    fn confirm_lengths(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        let nodes = self.network().node_count();
        if distances.len() != nodes as usize {
            return Err(Violation::DistanceCount {
                nodes,
                distances: distances.len(),
            });
        }
        if parents.len() != nodes as usize {
            return Err(Violation::ParentCount {
                nodes,
                parents: parents.len(),
            });
        }
        Ok(())
    }

    /// Confirms that every distance is infinite, or finite, not below zero and at most L,
    /// which keeps the sums of the later steps clear of saturation.
    fn confirm_range(&self, distances: &[C]) -> Result<(), Violation> {
        let is_out_of_range = |distance: &C| {
            !distance.is_valid()
                || *distance < C::ZERO
                || (!distance.is_infinite() && *distance > self.distance_limit())
        };
        match distances.iter().position(is_out_of_range) {
            Some(position) => Err(Violation::DistanceOutOfRange {
                node: NodeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }

    fn confirm_source(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        let source = self.source().index();
        if distances[source] != C::ZERO {
            return Err(Violation::SourceDistance);
        }
        if parents[source].is_some() {
            return Err(Violation::SourceParent);
        }
        Ok(())
    }

    /// Confirms that no usable arc from a node at a finite distance leads to a node whose
    /// distance is above the tail's distance plus the weight.
    fn confirm_feasible(&self, distances: &[C]) -> Result<(), Violation> {
        let network = self.network();
        for (position, (&[first, second], &weight)) in zip(network.edges(), self.weights()).enumerate() {
            if weight.is_infinite() {
                continue;
            }
            let is_shorter = |tail: NodeId, head: NodeId| {
                let from = distances[tail.index()];
                !from.is_infinite() && distances[head.index()] > from.plus(weight)
            };
            if is_shorter(first, second) || (!network.is_directed() && is_shorter(second, first)) {
                return Err(Violation::ShorterArc {
                    edge: EdgeId::new(position as u32),
                });
            }
        }
        Ok(())
    }

    /// Confirms that each node but the source has a tight parent edge from a node at a
    /// finite distance if its own distance is finite, and no parent if it is infinite.
    fn confirm_tight_parents(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        let network = self.network();
        for (position, (&distance, &parent)) in zip(distances, parents).enumerate() {
            let node = NodeId::new(position as u32);
            if node == self.source() {
                continue;
            }
            let edge = match (distance.is_infinite(), parent) {
                (true, None) => continue,
                (true, Some(_)) => return Err(Violation::UnreachedParent { node }),
                (false, None) => return Err(Violation::MissingParent { node }),
                (false, Some(edge)) => edge,
            };
            if edge.index() >= network.edges().len() {
                return Err(Violation::UnknownEdge { node, edge });
            }
            let weight = self.weights()[edge.index()];
            let tail = match network.tail_entering(edge, node) {
                Some(tail) if !weight.is_infinite() => tail,
                _ => return Err(Violation::WrongParent { node, edge }),
            };
            let from = distances[tail.index()];
            if from.is_infinite() || distance != from.plus(weight) {
                return Err(Violation::LooseParent { node, edge });
            }
        }
        Ok(())
    }

    /// Confirms that the parents of every node at a finite distance lead back to the
    /// source. Each walk marks the nodes it passes, stops at a node known to lead to the
    /// source, and then marks its nodes as leading there too, so the whole takes O(n) time.
    fn confirm_acyclic(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        let network = self.network();
        let tail = |node: NodeId| {
            let edge = parents[node.index()].expect("a tight parent check gives every finite node a parent");
            network
                .tail_entering(edge, node)
                .expect("a tight parent check confirms that each parent enters its node")
        };
        let mut marks = vec![Mark::Unseen; distances.len()];
        marks[self.source().index()] = Mark::LeadsToSource;
        for (position, distance) in distances.iter().enumerate() {
            let start = NodeId::new(position as u32);
            if distance.is_infinite() || marks[start.index()] != Mark::Unseen {
                continue;
            }
            let mut node = start;
            while marks[node.index()] == Mark::Unseen {
                marks[node.index()] = Mark::OnWalk;
                node = tail(node);
            }
            if marks[node.index()] == Mark::OnWalk {
                return Err(Violation::ParentCycle { node });
            }
            let mut node = start;
            while marks[node.index()] == Mark::OnWalk {
                marks[node.index()] = Mark::LeadsToSource;
                node = tail(node);
            }
        }
        Ok(())
    }
}

/// What the walks of [`Instance::confirm_acyclic`] know about a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Unseen,
    /// The current walk has passed the node.
    OnWalk,
    LeadsToSource,
}

/// The reason a claimed result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// A result needs one distance per node.
    DistanceCount { nodes: u32, distances: usize },
    /// A result needs one parent entry per node.
    ParentCount { nodes: u32, parents: usize },
    /// This node's distance is NaN, negative infinity or below zero, or finite and above
    /// the limit L that the [module documentation](super#range) gives.
    DistanceOutOfRange { node: NodeId },
    /// The source's distance is not zero.
    SourceDistance,
    /// The source has a parent.
    SourceParent,
    /// This edge leads to a node whose distance is above the tail's distance plus the
    /// weight, so that distance is too high, or a claimed infinity is reachable.
    ShorterArc { edge: EdgeId },
    /// This node has a finite distance and no parent.
    MissingParent { node: NodeId },
    /// This node has an infinite distance and a parent.
    UnreachedParent { node: NodeId },
    /// The graph has no such edge.
    UnknownEdge { node: NodeId, edge: EdgeId },
    /// This parent edge is infinite or does not enter the node.
    WrongParent { node: NodeId, edge: EdgeId },
    /// This node's distance is not its parent's distance plus the parent edge's weight.
    LooseParent { node: NodeId, edge: EdgeId },
    /// Following parents from a node returns to this node, so they do not trace a path.
    ParentCycle { node: NodeId },
    /// The sum of the distances overflows the cost type.
    SumOverflow,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::DistanceCount { nodes, distances } => {
                write!(formatter, "the graph has {nodes} nodes but {distances} distances")
            }
            Self::ParentCount { nodes, parents } => {
                write!(formatter, "the graph has {nodes} nodes but {parents} parents")
            }
            Self::DistanceOutOfRange { node } => {
                write!(formatter, "the distance of node {} is out of range", node.index())
            }
            Self::SourceDistance => write!(formatter, "the source's distance is not zero"),
            Self::SourceParent => write!(formatter, "the source has a parent"),
            Self::ShorterArc { edge } => write!(formatter, "edge {} gives a shorter path", edge.index()),
            Self::MissingParent { node } => write!(formatter, "node {} has a distance and no parent", node.index()),
            Self::UnreachedParent { node } => {
                write!(formatter, "node {} has a parent but no distance", node.index())
            }
            Self::UnknownEdge { node, edge } => {
                write!(
                    formatter,
                    "node {} has parent {}, which the graph lacks",
                    node.index(),
                    edge.index()
                )
            }
            Self::WrongParent { node, edge } => {
                write!(
                    formatter,
                    "edge {} cannot be the parent of node {}",
                    edge.index(),
                    node.index()
                )
            }
            Self::LooseParent { node, edge } => {
                write!(
                    formatter,
                    "edge {} does not give node {} its distance",
                    edge.index(),
                    node.index()
                )
            }
            Self::ParentCycle { node } => write!(formatter, "the parents return to node {}", node.index()),
            Self::SumOverflow => write!(formatter, "the sum of the distances overflows the cost type"),
        }
    }
}

impl Error for Violation {}
