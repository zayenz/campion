//! Shows that a warm [`MatchingWorkspace`] or [`GeneralMatchingWorkspace`] allocates
//! nothing. This binary installs the counting allocator, so it holds only what needs it.

use campion_graph::generators::{RandomBipartite, gnm, random_bipartite};
use campion_graph::matching::{GeneralMatchingWorkspace, MatchingWorkspace};
use campion_graph::{EdgeId, Graph, Mask, View, two_colour};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    // This seed leaves the search work to do, so its buffers are measured too.
    let RandomBipartite { graph, sides } = random_bipartite(500, 500, 1500, 0).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.maximum_bipartite(&graph, &sides).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.phases() > 0);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let large = random_bipartite(300, 300, 800, 1).unwrap();
    let small = random_bipartite(50, 40, 120, 2).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&large.graph, &large.sides).unwrap();

    let allocations = allocations_in(|| workspace.maximum_bipartite(&small.graph, &small.sides).unwrap());

    assert_eq!(allocations, 0);
}

/// The busiest node of the second graph has a higher degree than any of the first.
#[test]
fn a_warm_workspace_takes_a_smaller_graph_with_a_busier_node_without_allocating() {
    let large = random_bipartite(300, 300, 800, 1).unwrap();
    let leaves: Vec<u32> = (1..100).collect();
    let star = Graph::from_edges(100, &vec![0; leaves.len()], &leaves).unwrap();
    let sides = two_colour(&star).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&large.graph, &large.sides).unwrap();

    let allocations = allocations_in(|| workspace.maximum_bipartite(&star, &sides).unwrap());

    assert_eq!(allocations, 0);
}

#[test]
fn a_warm_workspace_repairs_without_allocating() {
    let RandomBipartite { graph, sides } = random_bipartite(500, 500, 1500, 0).unwrap();
    let mut hidden = Mask::showing_all(graph.edge_count());
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();
    let mut searches = 0;

    let allocations = allocations_in(|| {
        for _ in 0..50 {
            hidden.hide(workspace.edges()[0].index());
            let view = View {
                nodes: None,
                edges: Some(&hidden),
            };
            workspace.repair(&graph, &sides, view).unwrap();
            searches += workspace.searches();
        }
    });

    assert_eq!(allocations, 0);
    assert!(searches > 0);
}

#[test]
fn a_cold_repair_warms_up_the_workspace_for_later_repairs() {
    let RandomBipartite { graph, sides } = random_bipartite(200, 200, 600, 2).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.repair(&graph, &sides, View::ALL).unwrap();

    let allocations = allocations_in(|| workspace.repair(&graph, &sides, View::ALL).unwrap());

    assert_eq!(allocations, 0);
}

#[test]
fn a_repair_warms_up_the_workspace_for_a_solve_from_scratch() {
    let RandomBipartite { graph, sides } = random_bipartite(200, 200, 600, 2).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.repair(&graph, &sides, View::ALL).unwrap();

    let allocations = allocations_in(|| workspace.maximum_bipartite(&graph, &sides).unwrap());

    assert_eq!(allocations, 0);
}

/// Every second edge of `graph`, a seed that conflicts with itself and leaves the search
/// work to do.
fn alternate_edges(graph: &Graph) -> Vec<EdgeId> {
    (0..graph.edge_count()).step_by(2).map(EdgeId::new).collect()
}

#[test]
fn a_warm_general_workspace_repeats_a_solve_without_allocating() {
    let graph = gnm(1000, 1500, 0).unwrap();
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum(&graph);

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.maximum(&graph);
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.searches() > 0);
    assert!(workspace.blossoms() > 0);
}

#[test]
fn a_warm_general_workspace_solves_a_smaller_graph_without_allocating() {
    let large = gnm(1000, 1500, 0).unwrap();
    let small = gnm(100, 150, 1).unwrap();
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum(&large);

    let allocations = allocations_in(|| workspace.maximum(&small));

    assert_eq!(allocations, 0);
    assert!(workspace.searches() > 0);
    assert!(workspace.blossoms() > 0);
}

/// The busiest node of the second graph has a higher degree than any of the first.
#[test]
fn a_warm_general_workspace_takes_a_smaller_graph_with_a_busier_node_without_allocating() {
    let large = gnm(1000, 1500, 0).unwrap();
    let leaves: Vec<u32> = (1..100).collect();
    let star = Graph::from_edges(100, &vec![0; leaves.len()], &leaves).unwrap();
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum(&large);

    let allocations = allocations_in(|| workspace.maximum(&star));

    assert_eq!(allocations, 0);
    assert!(workspace.searches() > 0);
}

#[test]
fn a_warm_start_warms_up_the_general_workspace_for_a_solve_without_a_seed() {
    let graph = gnm(1000, 1500, 0).unwrap();
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum_from(&graph, &[]);

    let allocations = allocations_in(|| workspace.maximum(&graph));

    assert_eq!(allocations, 0);
}

#[test]
fn a_warm_general_workspace_warm_starts_without_allocating() {
    let graph = gnm(1000, 1500, 0).unwrap();
    let seed = alternate_edges(&graph);
    let mut workspace = GeneralMatchingWorkspace::new();
    workspace.maximum_from(&graph, &seed);

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.maximum_from(&graph, &seed);
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.searches() > 0);
    assert!(workspace.blossoms() > 0);
}
