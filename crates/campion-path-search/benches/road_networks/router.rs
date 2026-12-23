//! The searches that answer a query between two nodes, behind one interface, and the
//! reverse Dijkstra solve that answers a batch of sources to one target.

use campion_graph::{Digraph, NodeId};
use campion_path_search::astar::AStarWorkspace;
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
use campion_path_search::dijkstra::DijkstraWorkspace;
use campion_path_search::single_source::Instance;

use crate::coordinates::CoordinateHeuristic;
use crate::dijkstra_to_target::DijkstraToTarget;

/// A way to answer a query between two nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contender {
    /// A query through the contraction hierarchy.
    Hierarchy,
    /// The library's bidirectional Dijkstra.
    Bidirectional,
    /// The library's A* with the coordinate heuristic, whose table for the target is
    /// filled as part of the query.
    AStarCoordinates,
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
            Self::AStarCoordinates => "A*, coordinate heuristic (table filled per query)",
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
    ) -> Self {
        let first = NodeId::new(0);
        let nodes = graph.node_count() as usize;
        Self {
            instance: Instance::directed(graph, weights, first).expect("the road weights are valid"),
            reverse_instance: Instance::directed(reverse, weights, first).expect("the road weights are valid"),
            hierarchy,
            coordinates,
            query: QueryWorkspace::new(),
            bidirectional: BidirectionalWorkspace::new(),
            astar: AStarWorkspace::new(),
            heuristic: vec![0; nodes],
            zero_heuristic: vec![0; nodes],
            dijkstra: DijkstraToTarget::new(graph, weights),
            reverse_dijkstra: DijkstraWorkspace::new(),
        }
    }

    /// Returns the contenders this network supports: all but the coordinate heuristic when
    /// it has no coordinates.
    pub fn contenders(&self) -> Vec<Contender> {
        let mut contenders = vec![Contender::Hierarchy, Contender::Bidirectional];
        if self.coordinates.is_some() {
            contenders.push(Contender::AStarCoordinates);
        }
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
            Contender::AStarCoordinates => {
                let coordinates = self.coordinates.expect("the network has coordinates");
                coordinates.fill_toward(target, &mut self.heuristic);
                self.astar
                    .query(&instance, target, &self.heuristic)
                    .expect("the coordinate heuristic is consistent");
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

    /// Returns each node's distance from `source`, by the library's full Dijkstra solve,
    /// which every answer is checked against.
    pub fn reference_distances(&self, source: NodeId) -> Vec<Option<i64>> {
        let mut workspace = DijkstraWorkspace::new();
        workspace
            .solve(&self.instance.with_source(source))
            .expect("road weights are not negative");
        workspace.distances().iter().map(|&distance| finite(distance)).collect()
    }
}

/// Returns `distance`, or `None` if it is the infinite distance of an unreachable node.
fn finite(distance: i64) -> Option<i64> {
    (distance != i64::MAX).then_some(distance)
}
