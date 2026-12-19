//! Contraction hierarchy queries against checked Dijkstra and against the evidence of a
//! search on the original graph, and the cross-check of a query against wrong claims.

use campion_graph::generators::{directed_gnm, fill_weights, grid_digraph};
use campion_graph::{Digraph, EdgeId, NodeId};
use campion_path_search::contraction_hierarchy::{
    ContractionHierarchy, HierarchyError, QueryViolation, QueryWorkspace, UnknownNode, check_query,
};
use campion_path_search::dijkstra::{DijkstraWorkspace, NegativeWeight};
use campion_path_search::single_source::{Instance, PathError, PointToPointEvidence, PointToPointViolation};
use campion_testkit::property_config;
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target and its weight.
type Edge = (u32, u32, i64);

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

fn weights(edges: u32, seed: u64) -> Vec<i64> {
    let mut weights = vec![0; edges as usize];
    fill_weights(&mut weights, 1..=1000, seed).unwrap();
    weights
}

fn grid(rows: u32, columns: u32) -> (Digraph, Vec<i64>) {
    let graph = grid_digraph(rows, columns).unwrap();
    let weights = weights(graph.edge_count(), 1);
    (graph, weights)
}

/// Returns `count` nodes of `graph` drawn from `seed`, repeats possible.
fn sampled_nodes(graph: &Digraph, count: usize, seed: u64) -> Vec<NodeId> {
    let mut ids = vec![0; count];
    fill_weights(&mut ids, 0..=i64::from(graph.node_count()) - 1, seed).unwrap();
    ids.into_iter().map(|id| NodeId::new(id as u32)).collect()
}

fn every_node(graph: &Digraph) -> Vec<NodeId> {
    (0..graph.node_count()).map(NodeId::new).collect()
}

/// Queries every pair of a source and a target, compares each distance with that of a
/// checked Dijkstra solve, and confirms each answer with [`check_query`] and with the
/// evidence of [`QueryWorkspace::search_evidence`].
fn assert_queries_agree(graph: &Digraph, weights: &[i64], sources: &[NodeId], targets: &[NodeId]) {
    let hierarchy = ContractionHierarchy::build(graph, weights).unwrap();
    let mut workspace = QueryWorkspace::new();
    let mut dijkstra = DijkstraWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    for &source in sources {
        let instance = Instance::directed(graph, weights, source).unwrap();
        dijkstra.solve(&instance).unwrap();
        assert_eq!(
            instance.check_shortest_paths(dijkstra.distances(), dijkstra.parents()),
            Ok(())
        );
        for &target in targets {
            workspace.query(&hierarchy, source, target).unwrap();
            let expected = Some(dijkstra.distances()[target.index()]).filter(|&distance| distance != INFINITE);
            assert_eq!(workspace.distance(), expected, "{source:?} to {target:?}");
            assert_eq!(
                check_query(&instance, target, workspace.distance(), workspace.path()),
                Ok(()),
                "{source:?} to {target:?}"
            );
            workspace.search_evidence(&instance, &mut evidence).unwrap();
            assert_eq!(
                instance.check_point_to_point(target, workspace.distance(), workspace.path(), &evidence),
                Ok(()),
                "{source:?} to {target:?}"
            );
        }
    }
}

#[test]
fn small_grids_agree_with_dijkstra_for_every_pair() {
    for (rows, columns) in [(1, 1), (1, 7), (7, 1), (3, 4)] {
        let (graph, weights) = grid(rows, columns);
        let nodes = every_node(&graph);
        assert_queries_agree(&graph, &weights, &nodes, &nodes);
    }
}

#[test]
fn larger_grids_agree_with_dijkstra_on_sampled_pairs() {
    let (graph, weights) = grid(12, 17);
    assert_queries_agree(&graph, &weights, &every_node(&graph), &sampled_nodes(&graph, 25, 2));

    let (graph, weights) = grid(40, 40);
    assert_queries_agree(
        &graph,
        &weights,
        &sampled_nodes(&graph, 8, 3),
        &sampled_nodes(&graph, 64, 4),
    );
}

#[test]
fn a_sparse_random_digraph_agrees_with_dijkstra_including_unreachable_pairs() {
    let graph = directed_gnm(300, 450, 5).unwrap();
    let weights = weights(graph.edge_count(), 6);
    let sources = sampled_nodes(&graph, 10, 7);
    let targets = sampled_nodes(&graph, 60, 8);
    assert_queries_agree(&graph, &weights, &sources, &targets);

    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();
    let unreachable = sources
        .iter()
        .flat_map(|&source| targets.iter().map(move |&target| (source, target)));
    let unreachable = unreachable
        .filter(|&(source, target)| {
            workspace.query(&hierarchy, source, target).unwrap();
            workspace.distance().is_none()
        })
        .count();
    assert!(unreachable > 0);
}

#[test]
fn contraction_adds_shortcuts_on_a_grid() {
    let (graph, weights) = grid(40, 40);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();

    assert_eq!(hierarchy.node_count(), 1600);
    assert!(hierarchy.shortcut_count() > 0);
}

/// A case of the property tests: edges that can be self-loops, parallel, zero and
/// infinite.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<Edge>,
}

/// A weight that is often zero and ties often, and one time in eight infinite.
fn small_weight() -> impl Strategy<Value = i64> {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

fn any_case() -> impl Strategy<Value = Case> {
    (1..=8_u32).prop_flat_map(|nodes| {
        let edge = (0..nodes, 0..nodes, small_weight());
        prop::collection::vec(edge, 0..=16).prop_map(move |edges| Case { nodes, edges })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_small_digraph_agrees_with_dijkstra_for_every_pair(case in any_case()) {
        let (graph, weights) = digraph(case.nodes, &case.edges);
        let nodes = every_node(&graph);
        assert_queries_agree(&graph, &weights, &nodes, &nodes);
    }
}

#[test]
fn a_query_from_a_node_to_itself_has_distance_zero_and_no_edges() {
    let (graph, weights) = digraph(2, &[(0, 1, 3), (1, 0, 4)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();

    workspace.query(&hierarchy, NodeId::new(1), NodeId::new(1)).unwrap();

    assert_eq!(workspace.distance(), Some(0));
    assert_eq!(workspace.path(), []);
}

#[test]
fn an_unreachable_target_has_no_distance_and_no_edges() {
    let (graph, weights) = digraph(3, &[(0, 1, 3), (2, 0, 1)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();
    workspace.query(&hierarchy, NodeId::new(2), NodeId::new(1)).unwrap();
    assert_eq!(workspace.distance(), Some(4));

    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2)).unwrap();

    assert_eq!(workspace.distance(), None);
    assert_eq!(workspace.path(), []);
}

#[test]
fn an_infinite_edge_is_absent() {
    let (graph, weights) = digraph(3, &[(0, 1, INFINITE), (0, 2, 1), (2, 1, 1), (1, 0, INFINITE)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();

    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(1)).unwrap();
    assert_eq!(workspace.distance(), Some(2));
    assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);

    workspace.query(&hierarchy, NodeId::new(1), NodeId::new(0)).unwrap();
    assert_eq!(workspace.distance(), None);
}

#[test]
fn the_lightest_parallel_edge_is_on_the_path_and_ties_go_to_the_lower_id() {
    let (graph, weights) = digraph(3, &[(0, 1, 5), (0, 1, 2), (1, 2, 1), (1, 2, 1), (1, 1, 0)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();

    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2)).unwrap();

    assert_eq!(workspace.distance(), Some(3));
    assert_eq!(workspace.path(), [EdgeId::new(1), EdgeId::new(2)]);
}

#[test]
fn a_reused_workspace_answers_a_smaller_hierarchy_as_a_fresh_one_does() {
    let (large, large_weights) = grid(12, 17);
    let (small, small_weights) = grid(3, 4);
    let large = ContractionHierarchy::build(&large, &large_weights).unwrap();
    let small = ContractionHierarchy::build(&small, &small_weights).unwrap();
    let mut reused = QueryWorkspace::new();
    reused.query(&large, NodeId::new(0), NodeId::new(203)).unwrap();

    for (source, target) in [(0, 11), (11, 0), (5, 6)] {
        let (source, target) = (NodeId::new(source), NodeId::new(target));
        let mut fresh = QueryWorkspace::new();
        fresh.query(&small, source, target).unwrap();
        reused.query(&small, source, target).unwrap();

        assert_eq!(reused.distance(), fresh.distance());
        assert_eq!(reused.path(), fresh.path());
    }
}

#[test]
fn building_twice_gives_equal_hierarchies() {
    let (grid_graph, grid_weights) = grid(40, 40);
    let gnm_graph = directed_gnm(300, 900, 9).unwrap();
    let gnm_weights = weights(gnm_graph.edge_count(), 10);

    for (graph, weights) in [(grid_graph, grid_weights), (gnm_graph, gnm_weights)] {
        let (sources, targets): (Vec<u32>, Vec<u32>) = graph
            .edges()
            .iter()
            .map(|&[source, target]| (source.index() as u32, target.index() as u32))
            .unzip();
        let rebuilt = Digraph::from_edges(graph.node_count(), &sources, &targets).unwrap();

        let first = ContractionHierarchy::build(&graph, &weights).unwrap();
        assert_eq!(ContractionHierarchy::build(&graph, &weights).unwrap(), first);
        assert_eq!(ContractionHierarchy::build(&rebuilt, &weights).unwrap(), first);
    }
}

#[test]
fn the_build_refuses_a_wrong_weight_count() {
    let (graph, _) = digraph(2, &[(0, 1, 1)]);

    assert_eq!(
        ContractionHierarchy::build(&graph, &[]),
        Err(HierarchyError::Path(PathError::WeightCount { edges: 1, weights: 0 }))
    );
}

#[test]
fn the_build_applies_the_single_source_range_rule() {
    let (graph, _) = digraph(3, &[(0, 1, 0), (1, 2, 0)]);

    assert_eq!(
        ContractionHierarchy::build(&graph, &[1 << 59, 1]),
        Err(HierarchyError::Path(PathError::Overflow))
    );
    let hierarchy = ContractionHierarchy::build(&graph, &[(1 << 59) - 1, (1 << 59) - 1]).unwrap();
    let mut workspace = QueryWorkspace::new();
    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2)).unwrap();
    assert_eq!(workspace.distance(), Some((1 << 60) - 2));
}

#[test]
fn the_build_refuses_a_negative_weight() {
    let (graph, weights) = digraph(3, &[(0, 1, 1), (1, 2, -1)]);

    assert_eq!(
        ContractionHierarchy::build(&graph, &weights),
        Err(HierarchyError::NegativeWeight(NegativeWeight { edge: EdgeId::new(1) }))
    );
}

#[test]
fn a_query_with_an_unknown_node_keeps_the_previous_answer() {
    let (graph, weights) = digraph(2, &[(0, 1, 7)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();
    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(1)).unwrap();

    let refused = workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2));

    assert_eq!(
        refused,
        Err(UnknownNode {
            node: NodeId::new(2),
            nodes: 2
        })
    );
    assert_eq!(workspace.distance(), Some(7));
    assert_eq!(workspace.path(), [EdgeId::new(0)]);
}

#[test]
fn a_graph_with_no_nodes_builds_and_refuses_every_query() {
    let (graph, weights) = digraph(0, &[]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();

    assert_eq!(hierarchy.node_count(), 0);
    assert_eq!(
        workspace.query(&hierarchy, NodeId::new(0), NodeId::new(0)),
        Err(UnknownNode {
            node: NodeId::new(0),
            nodes: 0
        })
    );
    assert_eq!(workspace.distance(), None);
}

/// The graph of the checks: 0 → 1 → 3 at weight 2, a heavier parallel arc 0 → 1, a
/// heavier way 0 → 2 → 3, an arc back from 3 to 0, and node 4, which nothing reaches.
fn check_graph() -> (Digraph, Vec<i64>) {
    digraph(5, &[(0, 1, 1), (1, 3, 1), (0, 1, 4), (0, 2, 2), (2, 3, 2), (3, 0, 0)])
}

fn checked(target: u32, distance: Option<i64>, path: &[u32]) -> Result<(), QueryViolation> {
    let (graph, weights) = check_graph();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let path: Vec<EdgeId> = path.iter().copied().map(EdgeId::new).collect();
    check_query(&instance, NodeId::new(target), distance, &path)
}

#[test]
fn the_check_accepts_a_shortest_path_and_an_unreachable_target() {
    assert_eq!(checked(3, Some(2), &[0, 1]), Ok(()));
    assert_eq!(checked(0, Some(0), &[]), Ok(()));
    assert_eq!(checked(4, None, &[]), Ok(()));
}

#[test]
fn the_check_refuses_a_wrong_distance() {
    let wrong = QueryViolation::WrongDistance { expected: Some(2) };
    // The heavier way through node 2 is a real path, but not a shortest one.
    assert_eq!(checked(3, Some(4), &[3, 4]), Err(wrong));
    assert_eq!(checked(3, Some(1), &[0, 1]), Err(wrong));
    assert_eq!(checked(3, None, &[]), Err(wrong));
    assert_eq!(
        checked(4, Some(3), &[0, 1]),
        Err(QueryViolation::WrongDistance { expected: None })
    );
}

#[test]
fn the_check_refuses_a_path_to_an_unreachable_target() {
    assert_eq!(checked(4, None, &[0]), Err(QueryViolation::UnexpectedPath));
}

#[test]
fn the_check_refuses_a_path_that_is_not_one() {
    assert_eq!(
        checked(3, Some(2), &[0, 9]),
        Err(QueryViolation::UnknownEdge { edge: EdgeId::new(9) })
    );
    assert_eq!(
        checked(3, Some(2), &[1, 0]),
        Err(QueryViolation::Disconnected { edge: EdgeId::new(1) })
    );
    assert_eq!(
        checked(3, Some(2), &[0, 1, 5, 0, 1]),
        Err(QueryViolation::RepeatedNode { node: NodeId::new(0) })
    );
    assert_eq!(
        checked(3, Some(2), &[0]),
        Err(QueryViolation::Open { end: NodeId::new(1) })
    );
    assert_eq!(checked(3, Some(2), &[2, 1]), Err(QueryViolation::PathWeight));
}

#[test]
fn the_check_refuses_an_infinite_edge_an_unknown_target_and_a_negative_weight() {
    let (graph, weights) = digraph(2, &[(0, 1, INFINITE), (0, 1, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    assert_eq!(
        check_query(&instance, NodeId::new(1), Some(1), &[EdgeId::new(0)]),
        Err(QueryViolation::Disconnected { edge: EdgeId::new(0) })
    );
    assert_eq!(
        check_query(&instance, NodeId::new(2), None, &[]),
        Err(QueryViolation::UnknownTarget { target: NodeId::new(2) })
    );

    let negative = [1, -1];
    let instance = Instance::directed(&graph, &negative, NodeId::new(0)).unwrap();
    assert_eq!(
        check_query(&instance, NodeId::new(1), Some(-1), &[EdgeId::new(1)]),
        Err(QueryViolation::NegativeWeight { edge: EdgeId::new(1) })
    );
}

/// Answers a query from node 0 of [`check_graph`] to `target` and returns the answer's
/// distance and path, with the evidence that a search of the original graph gives.
fn answer_with_evidence(target: u32) -> (Option<i64>, Vec<EdgeId>, PointToPointEvidence) {
    let (graph, weights) = check_graph();
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut workspace = QueryWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    workspace
        .query(&hierarchy, NodeId::new(0), NodeId::new(target))
        .unwrap();
    workspace.search_evidence(&instance, &mut evidence).unwrap();
    (workspace.distance(), workspace.path().to_vec(), evidence)
}

fn checked_with_evidence(
    target: u32,
    distance: Option<i64>,
    path: &[EdgeId],
    evidence: &PointToPointEvidence,
) -> Result<(), PointToPointViolation> {
    let (graph, weights) = check_graph();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    instance.check_point_to_point(NodeId::new(target), distance, path, evidence)
}

#[test]
fn evidence_passes_the_check_for_a_reachable_and_an_unreachable_target_and_the_source() {
    let (distance, path, evidence) = answer_with_evidence(3);
    assert_eq!(distance, Some(2));
    assert!(matches!(evidence, PointToPointEvidence::Potential(_)));
    assert_eq!(checked_with_evidence(3, distance, &path, &evidence), Ok(()));

    let (distance, path, evidence) = answer_with_evidence(4);
    assert_eq!(distance, None);
    assert!(matches!(evidence, PointToPointEvidence::UnreachableSet(_)));
    assert_eq!(checked_with_evidence(4, distance, &path, &evidence), Ok(()));

    let (distance, path, evidence) = answer_with_evidence(0);
    assert_eq!((distance, path.as_slice()), (Some(0), [].as_slice()));
    assert!(matches!(evidence, PointToPointEvidence::Potential(_)));
    assert_eq!(checked_with_evidence(0, distance, &path, &evidence), Ok(()));
}

#[test]
fn the_check_refuses_a_tampered_potential_and_a_wrong_answer_with_true_evidence() {
    let (distance, path, evidence) = answer_with_evidence(3);
    let PointToPointEvidence::Potential(potential) = evidence else {
        panic!("a reachable target has a potential");
    };
    assert_eq!(potential, [0, 1, 2, 2, 2]);
    let tampered = |node: usize, value: i64| {
        let mut potential = potential.clone();
        potential[node] = value;
        PointToPointEvidence::Potential(potential)
    };

    assert_eq!(
        checked_with_evidence(3, distance, &path, &tampered(3, 3)),
        Err(PointToPointViolation::PotentialDifference)
    );
    assert_eq!(
        checked_with_evidence(3, distance, &path, &tampered(1, 0)),
        Err(PointToPointViolation::ShorterArc { edge: EdgeId::new(1) })
    );
    // The heavier way through node 2 is a real path, but the true potential refuses it.
    let heavier = [EdgeId::new(3), EdgeId::new(4)];
    assert_eq!(
        checked_with_evidence(3, Some(4), &heavier, &PointToPointEvidence::Potential(potential)),
        Err(PointToPointViolation::PotentialDifference)
    );
}

#[test]
fn the_evidence_search_refuses_a_negative_weight() {
    let (graph, weights) = digraph(2, &[(0, 1, 1)]);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let mut workspace = QueryWorkspace::new();
    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(1)).unwrap();
    let negative = [-1];
    let instance = Instance::directed(&graph, &negative, NodeId::new(0)).unwrap();

    assert_eq!(
        workspace.search_evidence(&instance, &mut PointToPointEvidence::default()),
        Err(NegativeWeight { edge: EdgeId::new(0) })
    );
}
