//! A* and bidirectional Dijkstra against checked Dijkstra, on digraphs and undirected
//! graphs, their evidence through the point-to-point check, the refusals of each, and the
//! check's refusals of tampered answers.

use campion_graph::generators::{directed_gnm, fill_weights, gnm, grid, grid_digraph};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::astar::{AStarError, AStarWorkspace, GuidedInstance};
use campion_path_search::bidirectional::{BidirectionalError, BidirectionalWorkspace};
use campion_path_search::dijkstra::{DijkstraWorkspace, NegativeWeight};
use campion_path_search::single_source::{Instance, PointToPointEvidence, PointToPointViolation};
use campion_testkit::property_config;
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target and its weight.
type Edge = (u32, u32, i64);

/// A constant that A* adds to a heuristic, which keeps it consistent and makes the
/// target's value non-zero.
const SHIFT: i64 = 1_000_000;

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn graph(nodes: u32, edges: &[Edge]) -> (Graph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Graph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn random_weights(edges: u32, seed: u64) -> Vec<i64> {
    let mut weights = vec![0; edges as usize];
    fill_weights(&mut weights, 1..=1000, seed).unwrap();
    weights
}

/// Returns `count` nodes of a graph of `nodes` nodes drawn from `seed`, repeats possible.
fn sampled_nodes(nodes: u32, count: usize, seed: u64) -> Vec<NodeId> {
    let mut ids = vec![0; count];
    fill_weights(&mut ids, 0..=i64::from(nodes) - 1, seed).unwrap();
    ids.into_iter().map(|id| NodeId::new(id as u32)).collect()
}

fn every_node(nodes: u32) -> Vec<NodeId> {
    (0..nodes).map(NodeId::new).collect()
}

/// Returns the distance from every node to `target`, found by Dijkstra on `reversed`, the
/// graph with each arc turned round, as an instance from `target`.
fn distances_to(reversed: &Instance<'_, i64>) -> Vec<i64> {
    let mut dijkstra = DijkstraWorkspace::new();
    dijkstra.solve(reversed).unwrap();
    dijkstra.distances().to_vec()
}

/// Returns half of each distance to the target, and 1000 where that is larger or the
/// target is unreachable. Halving and capping keep a heuristic consistent.
fn halved_heuristic(distances_to_target: &[i64]) -> Vec<i64> {
    const CAP: i64 = 1000;
    let halve = |&distance: &i64| {
        if distance == INFINITE {
            CAP
        } else {
            (distance / 2).min(CAP)
        }
    };
    distances_to_target.iter().map(halve).collect()
}

/// Queries every pair of a source in `sources` and a target in `targets` with
/// bidirectional Dijkstra and with A*, with the zero heuristic, with one from
/// `heuristic_for` and with that one shifted by [`SHIFT`], compares each distance with that
/// of a checked Dijkstra solve, and confirms each answer and its evidence with
/// [`Instance::check_point_to_point`].
fn assert_queries_agree<'a>(
    instance_from: impl Fn(NodeId) -> Instance<'a, i64>,
    heuristic_for: impl Fn(NodeId) -> Vec<i64>,
    sources: &[NodeId],
    targets: &[NodeId],
) {
    let mut dijkstra = DijkstraWorkspace::new();
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    for &source in sources {
        let instance = instance_from(source);
        dijkstra.solve(&instance).unwrap();
        assert_eq!(
            instance.check_shortest_paths(dijkstra.distances(), dijkstra.parents()),
            Ok(())
        );
        let zero = vec![0; dijkstra.distances().len()];
        for &target in targets {
            let expected = Some(dijkstra.distances()[target.index()]).filter(|&distance| distance != INFINITE);
            let assert_answer =
                |distance: Option<i64>, path: &[EdgeId], evidence: &PointToPointEvidence, algorithm: &str| {
                    assert_eq!(distance, expected, "{algorithm} from {source:?} to {target:?}");
                    assert_eq!(
                        instance.check_point_to_point(target, distance, path, evidence),
                        Ok(()),
                        "{algorithm} from {source:?} to {target:?}"
                    );
                };

            bidirectional.query(&instance, target).unwrap();
            bidirectional.write_evidence(&mut evidence);
            assert_answer(
                bidirectional.distance(),
                bidirectional.path(),
                &evidence,
                "bidirectional",
            );
            let guided = heuristic_for(target);
            let shifted: Vec<i64> = guided.iter().map(|value| value + SHIFT).collect();
            let heuristics = [
                (&zero, "A* with zero"),
                (&guided, "A* with a heuristic"),
                (&shifted, "A* with a shifted heuristic"),
            ];
            for (heuristic, algorithm) in heuristics {
                astar.query(&instance, target, heuristic).unwrap();
                astar.write_evidence(heuristic, &mut evidence);
                assert_answer(astar.distance(), astar.path(), &evidence, algorithm);
            }
        }
    }
}

/// Asserts that every query on `graph` agrees with Dijkstra, with A* guided by halved
/// distances to the target.
fn assert_digraph_queries_agree(graph: &Digraph, weights: &[i64], sources: &[NodeId], targets: &[NodeId]) {
    let (heads, tails): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .map(|&[tail, head]| (head.index() as u32, tail.index() as u32))
        .unzip();
    let reversed = Digraph::from_edges(graph.node_count(), &heads, &tails).unwrap();
    let heuristic_for = |target| {
        let instance = Instance::directed(&reversed, weights, target).unwrap();
        halved_heuristic(&distances_to(&instance))
    };
    let instance_from = |source| Instance::directed(graph, weights, source).unwrap();
    assert_queries_agree(instance_from, heuristic_for, sources, targets);
}

/// Asserts that every query on `graph` agrees with Dijkstra, with A* guided by halved
/// distances to the target.
fn assert_graph_queries_agree(graph: &Graph, weights: &[i64], sources: &[NodeId], targets: &[NodeId]) {
    let instance_from = |source| Instance::undirected(graph, weights, source).unwrap();
    let heuristic_for = |target| halved_heuristic(&distances_to(&instance_from(target)));
    assert_queries_agree(instance_from, heuristic_for, sources, targets);
}

#[test]
fn grid_digraphs_agree_with_dijkstra() {
    let graph = grid_digraph(3, 4).unwrap();
    let weights = random_weights(graph.edge_count(), 1);
    let nodes = every_node(graph.node_count());
    assert_digraph_queries_agree(&graph, &weights, &nodes, &nodes);

    let graph = grid_digraph(30, 30).unwrap();
    let weights = random_weights(graph.edge_count(), 2);
    assert_digraph_queries_agree(&graph, &weights, &sampled_nodes(900, 6, 3), &sampled_nodes(900, 30, 4));
}

#[test]
fn a_sparse_random_digraph_agrees_with_dijkstra_including_unreachable_pairs() {
    let graph = directed_gnm(300, 450, 5).unwrap();
    let weights = random_weights(graph.edge_count(), 6);
    let sources = sampled_nodes(300, 10, 7);
    let targets = sampled_nodes(300, 60, 8);
    assert_digraph_queries_agree(&graph, &weights, &sources, &targets);

    let mut workspace = BidirectionalWorkspace::new();
    let unreachable = sources
        .iter()
        .flat_map(|&source| targets.iter().map(move |&target| (source, target)))
        .filter(|&(source, target)| {
            let instance = Instance::directed(&graph, &weights, source).unwrap();
            workspace.query(&instance, target).unwrap();
            workspace.distance().is_none()
        })
        .count();
    assert!(unreachable > 0);
}

#[test]
fn undirected_graphs_agree_with_dijkstra() {
    let graph = grid(4, 5).unwrap();
    let weights = random_weights(graph.edge_count(), 9);
    let nodes = every_node(graph.node_count());
    assert_graph_queries_agree(&graph, &weights, &nodes, &nodes);

    let graph = gnm(300, 420, 10).unwrap();
    let weights = random_weights(graph.edge_count(), 11);
    assert_graph_queries_agree(
        &graph,
        &weights,
        &sampled_nodes(300, 10, 12),
        &sampled_nodes(300, 60, 13),
    );
}

#[test]
fn a_manhattan_heuristic_guides_astar_on_a_grid() {
    // Every weight is at least one and each arc moves one step, so the number of steps to
    // the target is a consistent heuristic.
    let (rows, columns) = (20, 20);
    let graph = grid_digraph(rows, columns).unwrap();
    let weights = random_weights(graph.edge_count(), 14);
    let steps = |from: u32, to: u32| (from / columns).abs_diff(to / columns) + (from % columns).abs_diff(to % columns);
    let heuristic_for = |target: NodeId| {
        let target = target.index() as u32;
        (0..rows * columns).map(|node| i64::from(steps(node, target))).collect()
    };
    let instance_from = |source| Instance::directed(&graph, &weights, source).unwrap();
    let nodes = rows * columns;
    assert_queries_agree(
        instance_from,
        heuristic_for,
        &sampled_nodes(nodes, 5, 15),
        &sampled_nodes(nodes, 20, 16),
    );
}

#[test]
fn zero_weights_agree_with_dijkstra_and_give_evidence_that_passes() {
    let graph = grid_digraph(4, 5).unwrap();
    let weights = vec![0; graph.edge_count() as usize];
    let nodes = every_node(graph.node_count());
    assert_digraph_queries_agree(&graph, &weights, &nodes, &nodes);

    let graph = grid(4, 4).unwrap();
    let weights = vec![0; graph.edge_count() as usize];
    let nodes = every_node(graph.node_count());
    assert_graph_queries_agree(&graph, &weights, &nodes, &nodes);
}

#[test]
fn a_query_from_a_node_to_itself_has_distance_zero_and_no_edges() {
    let (graph, weights) = digraph(2, &[(0, 1, 3), (1, 0, 4)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(1)).unwrap();
    let mut evidence = PointToPointEvidence::default();

    let mut astar = AStarWorkspace::new();
    astar.query(&instance, NodeId::new(1), &[5, 2]).unwrap();
    assert_eq!((astar.distance(), astar.path()), (Some(0), &[][..]));
    astar.write_evidence(&[5, 2], &mut evidence);
    assert_eq!(
        instance.check_point_to_point(NodeId::new(1), Some(0), &[], &evidence),
        Ok(())
    );

    let mut bidirectional = BidirectionalWorkspace::new();
    bidirectional.query(&instance, NodeId::new(1)).unwrap();
    assert_eq!((bidirectional.distance(), bidirectional.path()), (Some(0), &[][..]));
    bidirectional.write_evidence(&mut evidence);
    assert_eq!(
        instance.check_point_to_point(NodeId::new(1), Some(0), &[], &evidence),
        Ok(())
    );
}

#[test]
fn a_heuristic_at_its_limit_on_the_target_gives_evidence_that_passes() {
    // Node 3 is out of the source's reach, so its value is the cap D + h(t) − h(3).
    let limit = i64::MAX / 2;
    let (graph, weights) = digraph(4, &[(0, 1, 2), (1, 2, 3), (0, 2, 10), (3, 2, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let heuristic = [0, 0, limit, 0];
    let mut workspace = AStarWorkspace::new();
    workspace.query(&instance, NodeId::new(2), &heuristic).unwrap();
    let mut evidence = PointToPointEvidence::default();

    workspace.write_evidence(&heuristic, &mut evidence);

    assert_eq!(evidence, PointToPointEvidence::Potential(vec![0, 2, 5, 5 + limit]));
    assert_eq!(
        instance.check_point_to_point(NodeId::new(2), Some(5), workspace.path(), &evidence),
        Ok(())
    );
}

#[test]
fn an_exhausted_forward_side_proves_the_target_unreachable() {
    // The source has no arc out, and the target has a region behind it.
    let (graph, weights) = digraph(4, &[(1, 0, 1), (2, 1, 1), (3, 2, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut workspace = BidirectionalWorkspace::new();
    workspace.query(&instance, NodeId::new(1)).unwrap();
    let mut evidence = PointToPointEvidence::default();

    workspace.write_evidence(&mut evidence);

    assert_eq!(workspace.distance(), None);
    assert_eq!(
        evidence,
        PointToPointEvidence::UnreachableSet(vec![true, false, false, false])
    );
    assert_eq!(
        instance.check_point_to_point(NodeId::new(1), None, &[], &evidence),
        Ok(())
    );
}

#[test]
fn an_exhausted_backward_side_proves_the_target_unreachable() {
    // Nothing enters the target, and the source has a region ahead of it.
    let (graph, weights) = digraph(4, &[(0, 2, 5), (2, 3, 5), (1, 0, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut bidirectional = BidirectionalWorkspace::new();
    bidirectional.query(&instance, NodeId::new(1)).unwrap();
    let mut astar = AStarWorkspace::new();
    astar.query(&instance, NodeId::new(1), &[0; 4]).unwrap();
    let mut evidence = PointToPointEvidence::default();
    let everything_but_the_target = PointToPointEvidence::UnreachableSet(vec![true, false, true, true]);

    bidirectional.write_evidence(&mut evidence);
    assert_eq!(evidence, everything_but_the_target);
    assert_eq!(
        instance.check_point_to_point(NodeId::new(1), None, &[], &evidence),
        Ok(())
    );

    astar.write_evidence(&[0; 4], &mut evidence);
    assert_eq!(evidence, everything_but_the_target);
}

#[test]
fn an_unreachable_target_has_no_distance_and_no_edges() {
    let (graph, weights) = digraph(3, &[(0, 1, 3), (2, 0, 1), (0, 2, INFINITE)]);
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    let reachable = Instance::directed(&graph, &weights, NodeId::new(2)).unwrap();
    astar.query(&reachable, NodeId::new(1), &[0, 0, 0]).unwrap();
    bidirectional.query(&reachable, NodeId::new(1)).unwrap();
    assert_eq!(astar.distance(), Some(4));
    assert_eq!(bidirectional.distance(), Some(4));

    let unreachable = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    astar.query(&unreachable, NodeId::new(2), &[0, 0, 0]).unwrap();
    bidirectional.query(&unreachable, NodeId::new(2)).unwrap();

    assert_eq!((astar.distance(), astar.path()), (None, &[][..]));
    assert_eq!((bidirectional.distance(), bidirectional.path()), (None, &[][..]));
}

#[test]
fn an_inconsistent_heuristic_is_refused() {
    let (graph, weights) = digraph(3, &[(0, 1, 2), (1, 2, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut workspace = AStarWorkspace::new();

    // h(1) = 2 is above w(1, 2) + h(2) = 1, though h(0) = 3 is consistent with h(1).
    let error = workspace.query(&instance, NodeId::new(2), &[3, 2, 0]).unwrap_err();

    assert_eq!(
        error,
        AStarError::InconsistentHeuristic {
            edge: EdgeId::new(1),
            tail: NodeId::new(1),
            head: NodeId::new(2),
        }
    );
}

#[test]
fn an_inconsistent_heuristic_is_refused_on_an_arc_the_search_would_never_relax() {
    // The search would settle the target through s → t at 10 before node a, whose key is
    // 101, so it would never relax a → t, where h(a) = 100 is above 1 + h(t).
    let (s, a, t) = (0, 1, 2);
    let (graph, weights) = digraph(3, &[(s, t, 10), (s, a, 1), (a, t, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(s)).unwrap();
    let mut workspace = AStarWorkspace::new();

    let error = workspace.query(&instance, NodeId::new(t), &[0, 100, 0]).unwrap_err();

    assert_eq!(
        error,
        AStarError::InconsistentHeuristic {
            edge: EdgeId::new(2),
            tail: NodeId::new(a),
            head: NodeId::new(t),
        }
    );
}

#[test]
fn a_guided_instance_refuses_an_inconsistent_heuristic() {
    // The graph of the test above: h(a) = 100 is above 1 + h(t) on the arc a → t.
    let (s, a, t) = (0, 1, 2);
    let (graph, weights) = digraph(3, &[(s, t, 10), (s, a, 1), (a, t, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(s)).unwrap();

    let error = GuidedInstance::new(&instance, &[0, 100, 0]).unwrap_err();

    assert_eq!(
        error,
        AStarError::InconsistentHeuristic {
            edge: EdgeId::new(2),
            tail: NodeId::new(a),
            head: NodeId::new(t),
        }
    );
}

#[test]
fn a_guided_instance_answers_queries_from_several_sources() {
    let graph = directed_gnm(300, 450, 5).unwrap();
    let weights = random_weights(graph.edge_count(), 6);
    let (heads, tails): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .map(|&[tail, head]| (head.index() as u32, tail.index() as u32))
        .unzip();
    let reversed = Digraph::from_edges(graph.node_count(), &heads, &tails).unwrap();
    let [estimated, other] = [NodeId::new(17), NodeId::new(123)];
    let heuristic = halved_heuristic(&distances_to(
        &Instance::directed(&reversed, &weights, estimated).unwrap(),
    ));
    let guided = GuidedInstance::new(
        &Instance::directed(&graph, &weights, NodeId::new(0)).unwrap(),
        &heuristic,
    )
    .unwrap();
    let mut dijkstra = DijkstraWorkspace::new();
    let mut astar = AStarWorkspace::new();
    let mut evidence = PointToPointEvidence::default();

    for source in sampled_nodes(300, 20, 7) {
        let instance = Instance::directed(&graph, &weights, source).unwrap();
        dijkstra.solve(&instance).unwrap();
        for target in [estimated, other] {
            astar.query_guided(&guided.with_source(source), target).unwrap();
            astar.write_evidence(&heuristic, &mut evidence);

            let expected = Some(dijkstra.distances()[target.index()]).filter(|&distance| distance != INFINITE);
            assert_eq!(astar.distance(), expected, "from {source:?} to {target:?}");
            assert_eq!(
                instance.check_point_to_point(target, astar.distance(), astar.path(), &evidence),
                Ok(()),
                "from {source:?} to {target:?}"
            );
        }
    }
}

#[test]
fn an_undirected_edge_needs_a_consistent_heuristic_both_ways() {
    let graph = Graph::from_edges(2, &[0], &[1]).unwrap();
    let instance = Instance::undirected(&graph, &[1], NodeId::new(0)).unwrap();
    let mut workspace = AStarWorkspace::new();

    let error = workspace.query(&instance, NodeId::new(0), &[0, 5]).unwrap_err();

    assert_eq!(
        error,
        AStarError::InconsistentHeuristic {
            edge: EdgeId::new(0),
            tail: NodeId::new(1),
            head: NodeId::new(0),
        }
    );
}

#[test]
fn an_infinite_edge_needs_no_consistent_heuristic() {
    let (graph, weights) = digraph(2, &[(0, 1, INFINITE)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut workspace = AStarWorkspace::new();

    workspace.query(&instance, NodeId::new(1), &[7, 0]).unwrap();

    assert_eq!(workspace.distance(), None);
}

#[test]
fn queries_are_refused_in_order_and_keep_the_previous_answer() {
    let (graph, weights) = digraph(2, &[(0, 1, 3)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    astar.query(&instance, NodeId::new(1), &[0, 0]).unwrap();
    bidirectional.query(&instance, NodeId::new(1)).unwrap();

    let unknown = NodeId::new(2);
    assert_eq!(
        astar.query(&instance, unknown, &[0]),
        Err(AStarError::UnknownTarget {
            target: unknown,
            nodes: 2
        })
    );
    assert_eq!(
        astar.query(&instance, NodeId::new(1), &[0]),
        Err(AStarError::HeuristicCount { nodes: 2, values: 1 })
    );
    assert_eq!(
        astar.query(&instance, NodeId::new(1), &[0, -1]),
        Err(AStarError::HeuristicOutOfRange { node: NodeId::new(1) })
    );
    assert_eq!(
        astar.query(&instance, NodeId::new(1), &[INFINITE, 0]),
        Err(AStarError::HeuristicOutOfRange { node: NodeId::new(0) })
    );
    let guided = GuidedInstance::new(&instance, &[0, 0]).unwrap();
    assert_eq!(
        astar.query_guided(&guided, unknown),
        Err(AStarError::UnknownTarget {
            target: unknown,
            nodes: 2
        })
    );
    assert_eq!(
        bidirectional.query(&instance, unknown),
        Err(BidirectionalError::UnknownTarget {
            target: unknown,
            nodes: 2
        })
    );
    assert_eq!((astar.distance(), astar.path()), (Some(3), &[EdgeId::new(0)][..]));
    assert_eq!(bidirectional.distance(), Some(3));

    let (graph, weights) = digraph(2, &[(0, 1, 3), (1, 0, -1)]);
    let negative = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let error = NegativeWeight { edge: EdgeId::new(1) };
    assert_eq!(
        astar.query(&negative, unknown, &[]),
        Err(AStarError::NegativeWeight(error))
    );
    assert_eq!(
        bidirectional.query(&negative, unknown),
        Err(BidirectionalError::NegativeWeight(error))
    );
}

/// Returns a digraph whose source 0 reaches target 2 at distance 5 by edges 0 and 1,
/// through node 1, and node 3, which it cannot reach. Edge 4 is infinite.
fn checked_digraph() -> (Digraph, Vec<i64>) {
    digraph(
        4,
        &[(0, 1, 2), (1, 2, 3), (0, 2, 10), (2, 0, 1), (0, 2, INFINITE), (3, 0, 1)],
    )
}

#[test]
fn the_check_refuses_a_tampered_distance_or_path() {
    let (graph, weights) = checked_digraph();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let potential = PointToPointEvidence::Potential(vec![0, 2, 5, 0]);
    let check = |distance: i64, path: &[u32]| {
        let path: Vec<EdgeId> = path.iter().map(|&edge| EdgeId::new(edge)).collect();
        instance.check_point_to_point(NodeId::new(2), Some(distance), &path, &potential)
    };
    assert_eq!(check(5, &[0, 1]), Ok(()));

    assert_eq!(check(6, &[0, 1]), Err(PointToPointViolation::PathWeight));
    assert_eq!(check(5, &[0]), Err(PointToPointViolation::Open { end: NodeId::new(1) }));
    assert_eq!(
        check(5, &[1]),
        Err(PointToPointViolation::Disconnected { edge: EdgeId::new(1) })
    );
    assert_eq!(
        check(5, &[4]),
        Err(PointToPointViolation::Disconnected { edge: EdgeId::new(4) })
    );
    assert_eq!(
        check(5, &[0, 1, 3, 2]),
        Err(PointToPointViolation::RepeatedNode { node: NodeId::new(0) })
    );
    assert_eq!(
        check(5, &[9]),
        Err(PointToPointViolation::UnknownEdge { edge: EdgeId::new(9) })
    );
    assert_eq!(
        instance.check_point_to_point(NodeId::new(9), Some(5), &[], &potential),
        Err(PointToPointViolation::UnknownTarget { target: NodeId::new(9) })
    );
}

#[test]
fn the_check_refuses_a_tampered_potential() {
    let (graph, weights) = checked_digraph();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let path = [EdgeId::new(0), EdgeId::new(1)];
    let check = |values: &[i64]| {
        let potential = PointToPointEvidence::Potential(values.to_vec());
        instance.check_point_to_point(NodeId::new(2), Some(5), &path, &potential)
    };
    assert_eq!(check(&[0, 2, 5, 0]), Ok(()));

    assert_eq!(check(&[0, 2, 6, 0]), Err(PointToPointViolation::PotentialDifference));
    // Lowering node 1 makes edge 1 rise above its weight.
    assert_eq!(
        check(&[0, 1, 5, 0]),
        Err(PointToPointViolation::ShorterArc { edge: EdgeId::new(1) })
    );
    assert_eq!(
        check(&[0, 2, 5]),
        Err(PointToPointViolation::PotentialCount { nodes: 4, values: 3 })
    );
    let set = PointToPointEvidence::UnreachableSet(vec![true, true, false, false]);
    assert_eq!(
        instance.check_point_to_point(NodeId::new(2), Some(5), &path, &set),
        Err(PointToPointViolation::NoPotential)
    );
}

#[test]
fn the_check_refuses_a_tampered_unreachable_set() {
    let (graph, weights) = checked_digraph();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let check = |members: &[bool], path: &[EdgeId]| {
        let set = PointToPointEvidence::UnreachableSet(members.to_vec());
        instance.check_point_to_point(NodeId::new(3), None, path, &set)
    };
    assert_eq!(check(&[true, true, true, false], &[]), Ok(()));

    assert_eq!(
        check(&[true, true, true, false], &[EdgeId::new(0)]),
        Err(PointToPointViolation::UnexpectedPath)
    );
    assert_eq!(
        check(&[false, true, true, false], &[]),
        Err(PointToPointViolation::SourceOutsideSet)
    );
    assert_eq!(
        check(&[true, true, true, true], &[]),
        Err(PointToPointViolation::TargetInSet)
    );
    assert_eq!(
        check(&[true, false, true, false], &[]),
        Err(PointToPointViolation::LeavingArc { edge: EdgeId::new(0) })
    );
    assert_eq!(
        check(&[true, true, true], &[]),
        Err(PointToPointViolation::SetCount { nodes: 4, flags: 3 })
    );
    let potential = PointToPointEvidence::Potential(vec![0, 2, 5, 0]);
    assert_eq!(
        instance.check_point_to_point(NodeId::new(3), None, &[], &potential),
        Err(PointToPointViolation::NoUnreachableSet)
    );
}

#[test]
fn the_check_reads_an_undirected_edge_in_both_orientations() {
    // Edge 0 runs from node 1 to the source, so only its reverse leaves the source.
    let (undirected, weights) = graph(3, &[(1, 0, 1), (1, 2, 1)]);
    let instance = Instance::undirected(&undirected, &weights, NodeId::new(0)).unwrap();
    let path = [EdgeId::new(0), EdgeId::new(1)];
    let check = |values: Vec<i64>| {
        instance.check_point_to_point(NodeId::new(2), Some(2), &path, &PointToPointEvidence::Potential(values))
    };
    assert_eq!(check(vec![0, 1, 2]), Ok(()));
    assert_eq!(
        check(vec![0, 5, 2]),
        Err(PointToPointViolation::ShorterArc { edge: EdgeId::new(0) })
    );

    let (undirected, weights) = graph(3, &[(1, 0, 1)]);
    let instance = Instance::undirected(&undirected, &weights, NodeId::new(0)).unwrap();
    let check = |members: Vec<bool>| {
        instance.check_point_to_point(
            NodeId::new(2),
            None,
            &[],
            &PointToPointEvidence::UnreachableSet(members),
        )
    };
    assert_eq!(check(vec![true, true, false]), Ok(()));
    assert_eq!(
        check(vec![true, false, false]),
        Err(PointToPointViolation::LeavingArc { edge: EdgeId::new(0) })
    );
}

#[test]
fn the_check_compares_potentials_across_the_whole_i64_range() {
    // Edge 1 runs from node 2, which the source cannot reach, to the source.
    let (graph, weights) = digraph(3, &[(0, 1, 3), (2, 0, 1), (2, 1, 4)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let path = [EdgeId::new(0)];
    let check = |values: Vec<i64>| {
        instance.check_point_to_point(NodeId::new(1), Some(3), &path, &PointToPointEvidence::Potential(values))
    };

    // Dijkstra's distances, with infinity for the node out of reach, and shifts of them to
    // either end of the range.
    assert_eq!(check(vec![0, 3, i64::MAX]), Ok(()));
    assert_eq!(check(vec![i64::MAX - 3, i64::MAX, i64::MAX]), Ok(()));
    assert_eq!(check(vec![i64::MIN, i64::MIN + 3, i64::MIN + 3]), Ok(()));

    assert_eq!(
        check(vec![i64::MAX - 3, i64::MAX, i64::MIN]),
        Err(PointToPointViolation::ShorterArc { edge: EdgeId::new(1) })
    );
    assert_eq!(
        check(vec![i64::MIN, i64::MAX, 0]),
        Err(PointToPointViolation::PotentialDifference)
    );
}

/// A case of the property tests: edges that can be self-loops, parallel, zero and
/// infinite, and an order of them.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<Edge>,
    order: Vec<usize>,
}

/// A weight that is often zero and ties often, and one time in eight infinite.
fn small_weight() -> impl Strategy<Value = i64> {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

fn any_case() -> impl Strategy<Value = Case> {
    (1..=8_u32).prop_flat_map(|nodes| {
        let edge = (0..nodes, 0..nodes, small_weight());
        prop::collection::vec(edge, 0..=16).prop_flat_map(move |edges| {
            let order = Just((0..edges.len()).collect::<Vec<_>>()).prop_shuffle();
            (Just(edges), order).prop_map(move |(edges, order)| Case { nodes, edges, order })
        })
    })
}

/// Returns the distance between every pair of nodes by both algorithms, bidirectional
/// first, in row-major order.
fn every_distance(graph: &Digraph, weights: &[i64]) -> Vec<[Option<i64>; 2]> {
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    let zero = vec![0; graph.node_count() as usize];
    let pairs = every_node(graph.node_count()).into_iter().flat_map(|source| {
        every_node(graph.node_count())
            .into_iter()
            .map(move |target| (source, target))
    });
    pairs
        .map(|(source, target)| {
            let instance = Instance::directed(graph, weights, source).unwrap();
            bidirectional.query(&instance, target).unwrap();
            astar.query(&instance, target, &zero).unwrap();
            [bidirectional.distance(), astar.distance()]
        })
        .collect()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_small_digraph_agrees_with_dijkstra_for_every_pair(case in any_case()) {
        let (graph, weights) = digraph(case.nodes, &case.edges);
        let nodes = every_node(case.nodes);
        assert_digraph_queries_agree(&graph, &weights, &nodes, &nodes);
    }

    #[test]
    fn any_small_undirected_graph_agrees_with_dijkstra_for_every_pair(case in any_case()) {
        let (graph, weights) = graph(case.nodes, &case.edges);
        let nodes = every_node(case.nodes);
        assert_graph_queries_agree(&graph, &weights, &nodes, &nodes);
    }

    #[test]
    fn permuting_the_edges_leaves_every_distance_unchanged(case in any_case()) {
        let (graph, weights) = digraph(case.nodes, &case.edges);
        let permuted: Vec<Edge> = case.order.iter().map(|&position| case.edges[position]).collect();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);

        prop_assert_eq!(every_distance(&graph, &weights), every_distance(&permuted_graph, &permuted_weights));
    }
}
