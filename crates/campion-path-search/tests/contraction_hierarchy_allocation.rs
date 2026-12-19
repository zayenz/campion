//! Shows that a warm [`QueryWorkspace`] answers queries, and searches for their evidence,
//! without allocating. This binary installs the counting allocator, so it holds only what
//! needs it.

use campion_graph::generators::{fill_weights, grid_digraph};
use campion_graph::{Digraph, NodeId};
use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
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

fn grid_hierarchy(rows: u32, columns: u32) -> ContractionHierarchy {
    let (graph, weights) = grid(rows, columns);
    ContractionHierarchy::build(&graph, &weights).unwrap()
}

/// Returns `count` pairs of nodes of `hierarchy` drawn from `seed`.
fn pairs(hierarchy: &ContractionHierarchy, count: usize, seed: u64) -> Vec<(NodeId, NodeId)> {
    let mut ids = vec![0; 2 * count];
    fill_weights(&mut ids, 0..=i64::from(hierarchy.node_count()) - 1, seed).unwrap();
    let node = |id: i64| NodeId::new(id as u32);
    ids.chunks(2).map(|pair| (node(pair[0]), node(pair[1]))).collect()
}

#[test]
fn a_warm_workspace_answers_new_pairs_without_allocating() {
    let hierarchy = grid_hierarchy(60, 60);
    let pairs = pairs(&hierarchy, 50, 2);
    let mut workspace = QueryWorkspace::new();
    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3599)).unwrap();
    let mut longest_path = 0;

    let allocations = allocations_in(|| {
        for &(source, target) in &pairs {
            workspace.query(&hierarchy, source, target).unwrap();
            longest_path = longest_path.max(workspace.path().len());
        }
    });

    assert_eq!(allocations, 0);
    assert!(longest_path > 60, "the longest path has {longest_path} edges");
}

#[test]
fn a_warm_workspace_answers_on_a_smaller_hierarchy_without_allocating() {
    let large = grid_hierarchy(60, 60);
    let small = grid_hierarchy(10, 12);
    let mut workspace = QueryWorkspace::new();
    workspace.query(&large, NodeId::new(0), NodeId::new(3599)).unwrap();

    let allocations = allocations_in(|| {
        workspace.query(&small, NodeId::new(0), NodeId::new(119)).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(!workspace.path().is_empty());
}

#[test]
fn a_warm_workspace_answers_on_a_smaller_hierarchy_of_the_other_direction_without_allocating() {
    // An outward star has its arcs in one direction of the hierarchy, and an inward star in
    // the other, so the smaller hierarchy has more arcs in the direction the larger lacks.
    let star = |nodes: u32, outward: bool| {
        let (hub, leaves) = (vec![0; nodes as usize - 1], (1..nodes).collect::<Vec<_>>());
        let (tails, heads) = if outward { (hub, leaves) } else { (leaves, hub) };
        let graph = Digraph::from_edges(nodes, &tails, &heads).unwrap();
        ContractionHierarchy::build(&graph, &vec![1; graph.edge_count() as usize]).unwrap()
    };
    let large = star(128, true);
    let small = star(64, false);
    let mut workspace = QueryWorkspace::new();
    workspace.query(&large, NodeId::new(0), NodeId::new(127)).unwrap();

    let allocations = allocations_in(|| {
        workspace.query(&small, NodeId::new(63), NodeId::new(0)).unwrap();
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.distance(), Some(1));
}

#[test]
fn a_warm_workspace_searches_evidence_without_allocating() {
    let (graph, weights) = grid(60, 60);
    let hierarchy = ContractionHierarchy::build(&graph, &weights).unwrap();
    let pairs = pairs(&hierarchy, 20, 3);
    let instances: Vec<_> = pairs
        .iter()
        .map(|&(source, _)| Instance::directed(&graph, &weights, source).unwrap())
        .collect();
    let first = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();
    let mut workspace = QueryWorkspace::new();
    let mut evidence = PointToPointEvidence::default();
    workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3599)).unwrap();
    workspace.search_evidence(&first, &mut evidence).unwrap();

    for (instance, &(source, target)) in instances.iter().zip(&pairs) {
        let allocations = allocations_in(|| {
            workspace.query(&hierarchy, source, target).unwrap();
            workspace.search_evidence(instance, &mut evidence).unwrap();
        });

        assert_eq!(allocations, 0, "{source:?} to {target:?}");
        assert_eq!(
            instance.check_point_to_point(target, workspace.distance(), workspace.path(), &evidence),
            Ok(())
        );
    }
}
