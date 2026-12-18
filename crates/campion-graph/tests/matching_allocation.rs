//! Shows that a warm [`MatchingWorkspace`], [`GeneralMatchingWorkspace`] or
//! [`WeightedMatchingWorkspace`] allocates nothing. This binary installs the counting
//! allocator, so it holds only what needs it.

use campion_graph::generators::{RandomBipartite, fill_weights, gnm, random_bipartite};
use campion_graph::matching::{
    FlatDuals, GeneralMatchingWorkspace, MatchingWorkspace, WeightedInstance, WeightedMatchingWorkspace,
};
use campion_graph::{EdgeId, Graph, Mask, NodeId, View, two_colour};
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

/// A random graph with weights that close blossoms.
fn weighted_gnm(nodes: u32, edges: u32, seed: u64) -> (Graph, Vec<i64>) {
    let mut weights = vec![0; edges as usize];
    fill_weights(&mut weights, 1..=100, seed).unwrap();
    (gnm(nodes, edges, seed).unwrap(), weights)
}

#[test]
fn a_warm_weighted_workspace_repeats_a_solve_without_allocating() {
    let (graph, weights) = weighted_gnm(300, 1500, 0);
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_weight(&graph, &weights).unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            workspace.maximum_weight(&graph, &weights).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.blossoms() > 0);
    assert_eq!(workspace.duals().doubled_nodes.len(), 300);
}

#[test]
fn a_warm_weighted_workspace_writes_its_duals_without_allocating() {
    let (graph, weights) = weighted_gnm(300, 1500, 0);
    let mut workspace = WeightedMatchingWorkspace::new();
    let mut duals = FlatDuals::new();
    workspace.maximum_weight(&graph, &weights).unwrap();
    workspace.write_duals(&mut duals);

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            workspace.maximum_weight(&graph, &weights).unwrap();
            workspace.write_duals(&mut duals);
        }
    });

    assert_eq!(allocations, 0);
    assert!(duals.blossoms().next().is_some());
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(instance.check_maximum_weight_flat(workspace.edges(), &duals), Ok(()));
}

#[test]
fn a_warm_weighted_workspace_repeats_a_largest_solve_without_allocating() {
    let (graph, weights) = weighted_gnm(300, 1500, 1);
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(&graph, &weights).unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            workspace.maximum_cardinality(&graph, &weights).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.blossoms() > 0);
}

#[test]
fn a_warm_weighted_workspace_solves_a_smaller_graph_without_allocating() {
    let (large, large_weights) = weighted_gnm(300, 1500, 2);
    let (small, small_weights) = weighted_gnm(60, 200, 3);
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_weight(&large, &large_weights).unwrap();
    workspace.maximum_cardinality(&large, &large_weights).unwrap();

    let allocations = allocations_in(|| {
        workspace.maximum_weight(&small, &small_weights).unwrap();
        workspace.maximum_cardinality(&small, &small_weights).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(workspace.blossoms() > 0);
}

/// The ring needs no barrier and the stars need one of 50 nodes, so this measures what a
/// solve reserves rather than what the last one used.
#[test]
fn a_warm_weighted_workspace_takes_a_larger_barrier_without_allocating() {
    let cycle: Vec<u32> = (0..300).collect();
    let next: Vec<u32> = (0..300).map(|node| (node + 1) % 300).collect();
    let ring = Graph::from_edges(300, &cycle, &next).unwrap();
    let centres: Vec<u32> = (0..100).map(|leaf| leaf % 50).collect();
    let leaves: Vec<u32> = (50..150).collect();
    let stars = Graph::from_edges(150, &centres, &leaves).unwrap();
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(&ring, &vec![1; 300]).unwrap();
    assert!(workspace.barrier().is_empty());
    let weights = vec![1; 100];

    let allocations = allocations_in(|| workspace.maximum_cardinality(&stars, &weights).unwrap());

    assert_eq!(allocations, 0);
    assert_eq!(workspace.barrier().len(), 50);
}

#[test]
fn a_warm_workspace_finds_hall_sets_without_allocating() {
    let RandomBipartite { graph, sides } = random_bipartite(500, 300, 900, 0).unwrap();
    let mut workspace = MatchingWorkspace::new();
    workspace.maximum_bipartite(&graph, &sides).unwrap();
    let free: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !sides.is_right(node) && workspace.mates()[node.index()].is_none())
        .collect();
    let mut largest = 0;

    let allocations = allocations_in(|| {
        for &node in &free {
            largest = largest.max(workspace.hall_set(&graph, View::ALL, node).unwrap().len());
        }
    });

    assert_eq!(allocations, 0);
    assert!(largest > 1, "no search went past its free node");
}
