use std::collections::VecDeque;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, Direction, SolutionChecker};
use campion_graph::{EdgeId, NodeId};

use super::{Cycle, Instance, NegativeCycle, ShortestPaths, distance_sum, magnitude};

/// Confirms that a result holds the shortest paths of the instance, as
/// [`Instance::check_shortest_paths`] does, and returns its [`distance_sum`].
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = ShortestPaths<C>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, paths: &ShortestPaths<C>) -> Result<C, Violation> {
        self.check_shortest_paths(&paths.distances, &paths.parents)?;
        distance_sum(&paths.distances).ok_or(Violation::SumOverflow)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `distances` are the shortest distances from the source and that
    /// `parents` trace shortest paths, both indexed by [`NodeId`]. The
    /// [module documentation](super#checking) gives the conditions and says why they
    /// suffice, which in exact arithmetic includes that the source reaches no negative
    /// cycle. On `i64` this is a proof. On `f64` it proves that the distances are the
    /// least path sums in the arithmetic of `f64`, but rounding can hide a negative cycle,
    /// as [its section](super#f64) shows. It is a proof as on `i64` only when the weights
    /// and the distances are integers and kW is at most 2⁵³.
    pub fn check_shortest_paths(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        self.confirm_lengths(distances.len(), parents.len())?;
        self.confirm_range(distances)?;
        self.confirm_source(distances, parents)?;
        self.confirm_feasible(distances)?;
        self.confirm_tight_parents(distances, parents)?;
        self.confirm_acyclic(distances, parents)
    }

    /// Checks that `lengths` are the longest path sums from the source and that `parents`
    /// trace longest paths, both indexed by [`NodeId`], by the reduction to
    /// [`check_shortest_paths`](Self::check_shortest_paths) on negated weights that
    /// [the module documentation](super#longest-paths) gives. A length of `None` claims
    /// that the source cannot reach the node. On `i64` this is a proof, which includes that
    /// the source reaches no cycle of positive total weight. On `f64` it proves the
    /// lengths the greatest path sums in the arithmetic of `f64`, with the limits that
    /// [its section](super#f64) gives.
    pub fn check_longest_paths(&self, lengths: &[Option<C>], parents: &[Option<EdgeId>]) -> Result<(), Violation> {
        self.confirm_lengths(lengths.len(), parents.len())?;
        let mut negated_lengths = Vec::with_capacity(lengths.len());
        for (position, &length) in lengths.iter().enumerate() {
            negated_lengths.push(match length {
                None => C::INFINITY,
                Some(length)
                    if length.is_valid() && !length.is_infinite() && magnitude(length) <= self.distance_limit() =>
                {
                    C::ZERO.minus(length)
                }
                Some(_) => {
                    return Err(Violation::DistanceOutOfRange {
                        node: NodeId::new(position as u32),
                    });
                }
            });
        }
        let negated_weights = self.negated_weights();
        let negated = self.reweighted(&negated_weights);
        negated
            .check_shortest_paths(&negated_lengths, parents)
            .map_err(|violation| match violation {
                Violation::ShorterArc { edge } => Violation::LongerArc { edge },
                violation => violation,
            })
    }

    fn confirm_lengths(&self, distances: usize, parents: usize) -> Result<(), Violation> {
        let nodes = self.network().node_count();
        if distances != nodes as usize {
            return Err(Violation::DistanceCount { nodes, distances });
        }
        if parents != nodes as usize {
            return Err(Violation::ParentCount { nodes, parents });
        }
        Ok(())
    }

    /// Confirms that every distance is infinite, or finite and at most L in magnitude,
    /// which keeps the sums of the later steps clear of saturation.
    fn confirm_range(&self, distances: &[C]) -> Result<(), Violation> {
        let is_out_of_range = |&distance: &C| {
            !distance.is_valid() || (!distance.is_infinite() && magnitude(distance) > self.distance_limit())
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

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `cycle` is a cycle of negative total weight that the source reaches,
    /// which on `i64` proves that no shortest paths exist. The
    /// [module documentation](super#checking) gives the conditions. On `f64` it proves
    /// the total, summed from zero in cycle order, negative in the arithmetic of `f64`
    /// only. It is a proof as on `i64` when the weights are integers and kW is at most
    /// 2⁵³.
    pub fn check_negative_cycle(&self, cycle: &NegativeCycle) -> Result<(), CycleViolation> {
        self.confirm_cycle(cycle.start, &cycle.edges)?;
        // At most n weights of magnitude at most W stay below 2nW, as the range rule
        // says, so this sum cannot saturate.
        let total = cycle
            .edges
            .iter()
            .fold(C::ZERO, |total, edge| total.plus(self.weights()[edge.index()]));
        if total >= C::ZERO {
            return Err(CycleViolation::NotNegative);
        }
        if !self.reaches(cycle.start) {
            return Err(CycleViolation::Unreached { start: cycle.start });
        }
        Ok(())
    }

    /// Checks that `cycle` is a cycle of edges of finite weight, which proves that the graph
    /// has no topological order, by steps 1 to 3 of the check of a negative cycle that
    /// [the module documentation](super#checking) gives. Its weights and whether the source
    /// reaches it do not matter. It uses no arithmetic, so it is a proof on either type.
    pub fn check_cycle(&self, cycle: &Cycle) -> Result<(), CycleViolation> {
        self.confirm_cycle(cycle.start, &cycle.edges)
    }

    /// Confirms that `edges` has at least one edge and at most n, that `start` is a node,
    /// and that the edges exist, have finite weights and form a walk from `start` back to
    /// it.
    fn confirm_cycle(&self, start: NodeId, edges: &[EdgeId]) -> Result<(), CycleViolation> {
        let network = self.network();
        let nodes = network.node_count();
        if edges.is_empty() || edges.len() > nodes as usize {
            return Err(CycleViolation::EdgeCount {
                nodes,
                edges: edges.len(),
            });
        }
        if start.index() >= nodes as usize {
            return Err(CycleViolation::UnknownStart { start });
        }
        let mut node = start;
        for &edge in edges {
            if edge.index() >= network.edges().len() {
                return Err(CycleViolation::UnknownEdge { edge });
            }
            node = match network.head_leaving(edge, node) {
                Some(head) if !self.weights()[edge.index()].is_infinite() => head,
                _ => return Err(CycleViolation::Disconnected { edge }),
            };
        }
        if node != start {
            return Err(CycleViolation::Open { end: node });
        }
        Ok(())
    }

    /// Returns whether the source reaches `target` by arcs of finite weight, found by a
    /// breadth-first search over the graph's arcs.
    fn reaches(&self, target: NodeId) -> bool {
        let network = self.network();
        let mut is_reached = vec![false; network.node_count() as usize];
        let mut queue = VecDeque::from([self.source()]);
        is_reached[self.source().index()] = true;
        while let Some(node) = queue.pop_front() {
            if node == target {
                return true;
            }
            for &arc in network.search_arcs(node) {
                let head = network.head(arc);
                if !self.weights()[arc.edge().index()].is_infinite() && !is_reached[head.index()] {
                    is_reached[head.index()] = true;
                    queue.push_back(head);
                }
            }
        }
        false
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
    /// This node's distance is NaN or negative infinity, or finite and above the limit L
    /// in magnitude that the [module documentation](super#range) gives.
    DistanceOutOfRange { node: NodeId },
    /// The source's distance is not zero.
    SourceDistance,
    /// The source has a parent.
    SourceParent,
    /// This edge leads to a node whose distance is above the tail's distance plus the
    /// weight, so that distance is too high, or a claimed infinity is reachable.
    ShorterArc { edge: EdgeId },
    /// This edge leads to a node whose length is below the tail's length plus the weight,
    /// so that length is too low, or a claimed `None` is reachable.
    LongerArc { edge: EdgeId },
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
            Self::LongerArc { edge } => write!(formatter, "edge {} gives a longer path", edge.index()),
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

/// The reason a claimed [`NegativeCycle`] does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CycleViolation {
    /// A cycle needs at least one edge and at most one per node.
    EdgeCount { nodes: u32, edges: usize },
    /// The graph has no node `start`.
    UnknownStart { start: NodeId },
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// This edge is infinite or cannot leave the node where the cycle has reached.
    Disconnected { edge: EdgeId },
    /// The edges end at this node rather than at the start.
    Open { end: NodeId },
    /// The total weight is not below zero.
    NotNegative,
    /// The source cannot reach the start, so the cycle does not affect its paths.
    Unreached { start: NodeId },
}

impl Display for CycleViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EdgeCount { nodes, edges } => {
                write!(
                    formatter,
                    "a cycle in a graph of {nodes} nodes cannot have {edges} edges"
                )
            }
            Self::UnknownStart { start } => write!(formatter, "the graph has no node {}", start.index()),
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::Disconnected { edge } => write!(formatter, "edge {} does not continue the cycle", edge.index()),
            Self::Open { end } => write!(formatter, "the cycle ends at node {}, not at its start", end.index()),
            Self::NotNegative => write!(formatter, "the cycle's weight is not negative"),
            Self::Unreached { start } => write!(formatter, "the source cannot reach node {}", start.index()),
        }
    }
}

impl Error for CycleViolation {}
