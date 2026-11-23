//! Shows that a warm [`ClosenessWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{fill_weights, grid, grid_digraph, ring_of_cliques};
use campion_network::closeness::ClosenessWorkspace;
use campion_network::distance::Instance;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Solves `instance` once to warm a workspace, then counts the allocations of five more
/// solves, and returns them with the distance total.
fn warm_allocations(instance: &Instance<'_>) -> (usize, u128) {
    let mut workspace = ClosenessWorkspace::new();
    let total = workspace.solve(instance).distance_total();
    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(instance);
        }
    });
    (allocations, total)
}

#[test]
fn a_warm_workspace_repeats_an_unweighted_solve_without_allocating() {
    let graph = ring_of_cliques(20, 5, 2, 1).unwrap();
    let (allocations, total) = warm_allocations(&Instance::undirected(&graph));

    assert_eq!(allocations, 0);
    assert!(total > 0);
}

#[test]
fn a_warm_workspace_repeats_a_weighted_solve_without_allocating() {
    let graph = ring_of_cliques(20, 5, 2, 2).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, 1..=9, 3).unwrap();
    let (allocations, total) = warm_allocations(&Instance::weighted_undirected(&graph, &weights).unwrap());

    assert_eq!(allocations, 0);
    assert!(total > 0);
}

#[test]
fn a_warm_workspace_repeats_a_directed_solve_without_allocating() {
    let graph = grid_digraph(10, 10).unwrap();
    let (allocations, total) = warm_allocations(&Instance::directed(&graph));

    assert_eq!(allocations, 0);
    assert!(total > 0);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let (ring, small) = (ring_of_cliques(20, 5, 2, 1).unwrap(), grid(5, 5).unwrap());
    let mut workspace = ClosenessWorkspace::new();
    workspace.solve(&Instance::undirected(&ring));
    let small = Instance::undirected(&small);

    let allocations = allocations_in(|| {
        workspace.solve(&small);
    });

    assert_eq!(allocations, 0);
}
