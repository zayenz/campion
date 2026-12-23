//! Shows that a warm [`AStarWorkspace`], also through a [`GuidedInstance`], and a warm
//! [`BidirectionalWorkspace`] answer queries, and write their evidence into warm evidence,
//! without allocating. This binary
//! installs the counting allocator, so it holds only what needs it.

use campion_graph::generators::{fill_weights, grid_digraph};
use campion_graph::{Digraph, NodeId};
use campion_path_search::astar::{AStarWorkspace, GuidedInstance};
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::single_source::{Instance, PointToPointEvidence};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn grid(rows: u32, columns: u32) -> (Digraph, Vec<i64>) {
    let graph = grid_digraph(rows, columns).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, 0..=1000, 1).unwrap();
    (graph, weights)
}

/// Returns `count` pairs of nodes of `graph` drawn from `seed`.
fn pairs(graph: &Digraph, count: usize, seed: u64) -> Vec<(NodeId, NodeId)> {
    let mut ids = vec![0; 2 * count];
    fill_weights(&mut ids, 0..=i64::from(graph.node_count()) - 1, seed).unwrap();
    let node = |id: i64| NodeId::new(id as u32);
    ids.chunks(2).map(|pair| (node(pair[0]), node(pair[1]))).collect()
}

#[test]
fn a_warm_workspace_answers_new_pairs_without_allocating() {
    let (graph, weights) = grid(40, 40);
    let pairs = pairs(&graph, 30, 2);
    let instances: Vec<_> = pairs
        .iter()
        .map(|&(source, _)| Instance::directed(&graph, &weights, source).unwrap())
        .collect();
    let heuristic = vec![0; graph.node_count() as usize];
    let last = NodeId::new(graph.node_count() - 1);
    let first = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    astar.query(&first, last, &heuristic).unwrap();
    bidirectional.query(&first, last).unwrap();
    let mut longest_path = 0;

    let allocations = allocations_in(|| {
        for (instance, &(_, target)) in instances.iter().zip(&pairs) {
            astar.query(instance, target, &heuristic).unwrap();
            bidirectional.query(instance, target).unwrap();
            assert_eq!(astar.distance(), bidirectional.distance());
            longest_path = longest_path.max(astar.path().len()).max(bidirectional.path().len());
        }
    });

    assert_eq!(allocations, 0);
    assert!(longest_path > 40, "the longest path has {longest_path} edges");
}

#[test]
fn a_warm_workspace_answers_guided_queries_without_allocating() {
    let (graph, weights) = grid(40, 40);
    let last = NodeId::new(graph.node_count() - 1);
    // The zero heuristic is consistent whatever the weights.
    let heuristic = vec![0; graph.node_count() as usize];
    let sources: Vec<NodeId> = pairs(&graph, 30, 2).into_iter().map(|(source, _)| source).collect();
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut astar = AStarWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    astar
        .query_guided(&GuidedInstance::new(&instance, &heuristic).unwrap(), last)
        .unwrap();
    astar.write_evidence(&heuristic, &mut evidence);
    let mut longest_path = 0;

    let allocations = allocations_in(|| {
        let guided = GuidedInstance::new(&instance, &heuristic).unwrap();
        for &source in &sources {
            astar.query_guided(&guided.with_source(source), last).unwrap();
            astar.write_evidence(&heuristic, &mut evidence);
            longest_path = longest_path.max(astar.path().len());
        }
    });

    assert_eq!(allocations, 0);
    assert!(longest_path > 40, "the longest path has {longest_path} edges");
}

#[test]
fn a_warm_workspace_answers_on_a_smaller_graph_without_allocating() {
    let (large, large_weights) = grid(40, 40);
    let (small, small_weights) = grid(10, 12);
    let warm = Instance::directed(&large, &large_weights, NodeId::new(0)).unwrap();
    let instance = Instance::directed(&small, &small_weights, NodeId::new(0)).unwrap();
    let heuristic = vec![0; small.node_count() as usize];
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    astar
        .query(&warm, NodeId::new(1599), &vec![0; large.node_count() as usize])
        .unwrap();
    bidirectional.query(&warm, NodeId::new(1599)).unwrap();

    let allocations = allocations_in(|| {
        astar.query(&instance, NodeId::new(119), &heuristic).unwrap();
        bidirectional.query(&instance, NodeId::new(119)).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(!astar.path().is_empty());
    assert!(!bidirectional.path().is_empty());
}

#[test]
fn evidence_written_into_warm_evidence_allocates_nothing() {
    let (graph, weights) = grid(20, 20);
    let pairs = pairs(&graph, 10, 3);
    let instances: Vec<_> = pairs
        .iter()
        .map(|&(source, _)| Instance::directed(&graph, &weights, source).unwrap())
        .collect();
    let heuristic = vec![0; graph.node_count() as usize];
    let first = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut astar = AStarWorkspace::new();
    let mut bidirectional = BidirectionalWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    astar.query(&first, NodeId::new(399), &heuristic).unwrap();
    bidirectional.query(&first, NodeId::new(399)).unwrap();
    astar.write_evidence(&heuristic, &mut evidence);

    let allocations = allocations_in(|| {
        for (instance, &(_, target)) in instances.iter().zip(&pairs) {
            astar.query(instance, target, &heuristic).unwrap();
            astar.write_evidence(&heuristic, &mut evidence);
            bidirectional.query(instance, target).unwrap();
            bidirectional.write_evidence(&mut evidence);
        }
    });

    assert_eq!(allocations, 0);
    assert!(matches!(evidence, PointToPointEvidence::Potential(_)));
}
