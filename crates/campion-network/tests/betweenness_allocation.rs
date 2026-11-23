//! Shows that a warm [`BetweennessWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{fill_weights, grid, grid_digraph, ring_of_cliques};
use campion_network::betweenness::{BetweennessOptions, BetweennessWorkspace, Counting};
use campion_network::distance::Instance;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Solves `instance` under `options` once to warm a workspace, then counts the
/// allocations of five more solves, and returns them with the largest betweenness.
fn warm_allocations(instance: &Instance<'_>, options: &BetweennessOptions) -> (usize, f64) {
    let mut workspace = BetweennessWorkspace::new();
    let maximum = workspace.solve(instance, options).unwrap().maximum();
    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(instance, options).unwrap();
        }
    });
    (allocations, maximum)
}

#[test]
fn a_warm_workspace_repeats_an_unweighted_solve_without_allocating() {
    let graph = ring_of_cliques(20, 5, 2, 1).unwrap();
    let (allocations, maximum) = warm_allocations(&Instance::undirected(&graph), &BetweennessOptions::default());

    assert_eq!(allocations, 0);
    assert!(maximum > 0.0);
}

#[test]
fn a_warm_workspace_repeats_a_weighted_solve_with_floating_counts_without_allocating() {
    let graph = ring_of_cliques(20, 5, 2, 2).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, 1..=9, 3).unwrap();
    let options = BetweennessOptions {
        counting: Counting::Float,
        normalized: true,
        endpoints: true,
    };
    let (allocations, maximum) = warm_allocations(&Instance::weighted_undirected(&graph, &weights).unwrap(), &options);

    assert_eq!(allocations, 0);
    assert!(maximum > 0.0);
}

#[test]
fn a_warm_workspace_repeats_a_directed_solve_without_allocating() {
    let graph = grid_digraph(10, 10).unwrap();
    let (allocations, maximum) = warm_allocations(&Instance::directed(&graph), &BetweennessOptions::default());

    assert_eq!(allocations, 0);
    assert!(maximum > 0.0);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let (ring, small) = (ring_of_cliques(20, 5, 2, 1).unwrap(), grid(5, 5).unwrap());
    let mut workspace = BetweennessWorkspace::new();
    let options = BetweennessOptions::default();
    workspace.solve(&Instance::undirected(&ring), &options).unwrap();
    let small = Instance::undirected(&small);

    let allocations = allocations_in(|| {
        workspace.solve(&small, &options).unwrap();
    });

    assert_eq!(allocations, 0);
}
