//! The searches that answer a query between two nodes, behind one interface, and the
//! ways to answer a batch of sources to one target: a reverse Dijkstra solve, and A* with
//! the heuristic checked once or per source.

use campion_graph::{Digraph, NodeId};
use campion_path_search::astar::{AStarWorkspace, GuidedInstance};
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
use campion_path_search::dijkstra::DijkstraWorkspace;
use campion_path_search::single_source::Instance;

use crate::coordinates::CoordinateHeuristic;
use crate::dijkstra_to_target::DijkstraToTarget;
use crate::landmarks::LandmarkHeuristic;

/// A heuristic whose table A* fills for each target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetHeuristic {
    /// The straight-line bound from the nodes' coordinates.
    Coordinates,
    /// The bound from the distances to and from landmarks.
    Landmarks,
}

impl TargetHeuristic {
    pub fn label(self) -> &'static str {
        match self {
            Self::Coordinates => "coordinate heuristic",
            Self::Landmarks => "landmark heuristic",
        }
    }
}

/// A way to answer a query between two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contender {
    /// A query through the contraction hierarchy.
    Hierarchy,
    /// The library's bidirectional Dijkstra.
    Bidirectional,
    /// The library's A* with a heuristic whose table for the target is filled as part of the
    /// query.
    AStar(TargetHeuristic),
    /// The library's A* with a heuristic of zero, which is Dijkstra's algorithm plus the
    /// A* query's check of every arc.
    AStarZero,
    /// Dijkstra's algorithm stopped when it settles the target.
    Dijkstra,
}

impl Contender {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hierarchy => "contraction hierarchy",
            Self::Bidirectional => "bidirectional Dijkstra",
            Self::AStar(TargetHeuristic::Coordinates) => "A*, coordinate heuristic (table filled per query)",
            Self::AStar(TargetHeuristic::Landmarks) => "A*, landmark heuristic (table filled per query)",
            Self::AStarZero => "A*, zero heuristic (Dijkstra baseline plus arc check)",
            Self::Dijkstra => "Dijkstra stopped at the target",
        }
    }
}

/// A road network with what each contender needs, and the workspaces they reuse.
pub struct Router<'a> {
    /// The network with its validated weights, whose source each query replaces.
    instance: Instance<'a, i64>,
    /// The network with every arc reversed, for the solve from a batch's target.
    reverse_instance: Instance<'a, i64>,
    hierarchy: &'a ContractionHierarchy,
    coordinates: Option<&'a CoordinateHeuristic>,
    landmarks: &'a LandmarkHeuristic,
    query: QueryWorkspace,
    bidirectional: BidirectionalWorkspace,
    astar: AStarWorkspace,
    /// The A* heuristic table, refilled for each target.
    heuristic: Vec<i64>,
    zero_heuristic: Vec<i64>,
    dijkstra: DijkstraToTarget<'a>,
    reverse_dijkstra: DijkstraWorkspace<i64>,
}

impl<'a> Router<'a> {
    pub fn new(
        graph: &'a Digraph,
        reverse: &'a Digraph,
        weights: &'a [i64],
        hierarchy: &'a ContractionHierarchy,
        coordinates: Option<&'a CoordinateHeuristic>,
        landmarks: &'a LandmarkHeuristic,
    ) -> Self {
        let first = NodeId::new(0);
        let nodes = graph.node_count() as usize;
        Self {
            instance: Instance::directed(graph, weights, first).expect("the road weights are valid"),
            reverse_instance: Instance::directed(reverse, weights, first).expect("the road weights are valid"),
            hierarchy,
            coordinates,
            landmarks,
            query: QueryWorkspace::new(),
            bidirectional: BidirectionalWorkspace::new(),
            astar: AStarWorkspace::new(),
            heuristic: vec![0; nodes],
            zero_heuristic: vec![0; nodes],
            dijkstra: DijkstraToTarget::new(graph, weights),
            reverse_dijkstra: DijkstraWorkspace::new(),
        }
    }

    /// Returns the heuristics this network supports: landmarks, and coordinates when it has
    /// them.
    pub fn heuristics(&self) -> Vec<TargetHeuristic> {
        let mut heuristics = Vec::with_capacity(2);
        if self.coordinates.is_some() {
            heuristics.push(TargetHeuristic::Coordinates);
        }
        heuristics.push(TargetHeuristic::Landmarks);
        heuristics
    }

    /// Returns the contenders this network supports: A* with each of its heuristics, and
    /// every other contender.
    pub fn contenders(&self) -> Vec<Contender> {
        let mut contenders = vec![Contender::Hierarchy, Contender::Bidirectional];
        contenders.extend(self.heuristics().into_iter().map(Contender::AStar));
        contenders.extend([Contender::AStarZero, Contender::Dijkstra]);
        contenders
    }

    /// Returns the distance from `source` to `target` that `contender` finds.
    pub fn distance(&mut self, contender: Contender, source: NodeId, target: NodeId) -> Option<i64> {
        let instance = self.instance.with_source(source);
        match contender {
            Contender::Hierarchy => {
                self.query
                    .query(self.hierarchy, source, target)
                    .expect("both nodes are in the hierarchy");
                self.query.distance()
            }
            Contender::Bidirectional => {
                self.bidirectional
                    .query(&instance, target)
                    .expect("the target is a node");
                self.bidirectional.distance()
            }
            Contender::AStar(kind) => {
                self.fill_heuristic(kind, target);
                self.astar
                    .query(&instance, target, &self.heuristic)
                    .unwrap_or_else(|error| panic!("the {}: {error}", kind.label()));
                self.astar.distance()
            }
            Contender::AStarZero => {
                self.astar
                    .query(&instance, target, &self.zero_heuristic)
                    .expect("a zero heuristic is consistent");
                self.astar.distance()
            }
            Contender::Dijkstra => self.dijkstra.distance(source, target),
        }
    }

    /// Replaces `distances` with the distance from each of `sources` to `target`, from one
    /// Dijkstra solve on the reversed network and a lookup per source.
    pub fn distances_by_reverse_solve(&mut self, sources: &[NodeId], target: NodeId, distances: &mut Vec<Option<i64>>) {
        self.reverse_dijkstra
            .solve(&self.reverse_instance.with_source(target))
            .expect("road weights are not negative");
        let solved = self.reverse_dijkstra.distances();
        distances.clear();
        distances.extend(sources.iter().map(|source| finite(solved[source.index()])));
    }

    /// Replaces `distances` with the distance from each of `sources` to `target`, by A* with
    /// the heuristic table filled and checked once, and a guided query per source.
    pub fn distances_by_validated_astar(
        &mut self,
        kind: TargetHeuristic,
        sources: &[NodeId],
        target: NodeId,
        distances: &mut Vec<Option<i64>>,
    ) {
        self.fill_heuristic(kind, target);
        let guided = GuidedInstance::new(&self.instance, &self.heuristic)
            .unwrap_or_else(|error| panic!("the {}: {error}", kind.label()));
        distances.clear();
        for &source in sources {
            self.astar
                .query_guided(&guided.with_source(source), target)
                .expect("the target is a node");
            distances.push(self.astar.distance());
        }
    }

    /// Replaces `distances` with the distance from each of `sources` to `target`, by A* with
    /// the heuristic table filled once, and a query per source that checks it again.
    pub fn distances_by_checked_astar(
        &mut self,
        kind: TargetHeuristic,
        sources: &[NodeId],
        target: NodeId,
        distances: &mut Vec<Option<i64>>,
    ) {
        self.fill_heuristic(kind, target);
        distances.clear();
        for &source in sources {
            self.astar
                .query(&self.instance.with_source(source), target, &self.heuristic)
                .unwrap_or_else(|error| panic!("the {}: {error}", kind.label()));
            distances.push(self.astar.distance());
        }
    }

    /// Returns how many nodes a contender that orders nodes by a key keys below the target:
    /// those with d(s, v) + h(v) < d(s, t) + h(t), or every node the source reaches if the
    /// target is unreachable, from the source's distances in `reference`. Each such node is
    /// settled, so this is a lower bound on the nodes searched, exact up to ties. Returns
    /// `None` for the hierarchy and bidirectional Dijkstra, which have no such key.
    pub fn search_space(&mut self, contender: Contender, reference: &[Option<i64>], target: NodeId) -> Option<usize> {
        let heuristic: &[i64] = match contender {
            Contender::Hierarchy | Contender::Bidirectional => return None,
            Contender::AStar(kind) => {
                self.fill_heuristic(kind, target);
                &self.heuristic
            }
            Contender::AStarZero | Contender::Dijkstra => &self.zero_heuristic,
        };
        let keys = reference
            .iter()
            .zip(heuristic)
            .filter_map(|(distance, &value)| distance.map(|distance| distance + value));
        Some(match reference[target.index()] {
            Some(distance) => {
                let target_key = distance + heuristic[target.index()];
                keys.filter(|&key| key < target_key).count()
            }
            None => keys.count(),
        })
    }

    /// Returns each node's distance from `source`, by the library's full Dijkstra solve,
    /// which every answer is checked against.
    pub fn reference_distances(&self, source: NodeId) -> Vec<Option<i64>> {
        let mut workspace = DijkstraWorkspace::new();
        workspace
            .solve(&self.instance.with_source(source))
            .expect("road weights are not negative");
        workspace.distances().iter().map(|&distance| finite(distance)).collect()
    }

    /// Fills the heuristic table with each node's bound on its distance to `target`.
    fn fill_heuristic(&mut self, kind: TargetHeuristic, target: NodeId) {
        match kind {
            TargetHeuristic::Coordinates => self
                .coordinates
                .expect("the network has coordinates")
                .fill_toward(target, &mut self.heuristic),
            TargetHeuristic::Landmarks => self.landmarks.fill_toward(target, &mut self.heuristic),
        }
    }
}

/// Returns `distance`, or `None` if it is the infinite distance of an unreachable node.
fn finite(distance: i64) -> Option<i64> {
    (distance != i64::MAX).then_some(distance)
}
