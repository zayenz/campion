//! Shows that a warm [`EccentricityWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{complete, fill_weights, grid, grid_digraph, path, ring_of_cliques};
use campion_network::distance::Instance;
use campion_network::eccentricity::EccentricityWorkspace;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Solves `instance` once to warm a workspace, then counts the allocations of five more
/// solves, and returns them with the diameter.
fn warm_allocations(instance: &Instance<'_>) -> (usize, u64) {
    let mut workspace = EccentricityWorkspace::new();
    let diameter = workspace.solve(instance).unwrap().diameter().unwrap();
    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(instance).unwrap();
        }
    });
    (allocations, diameter)
}

#[test]
fn a_warm_workspace_repeats_an_unweighted_solve_without_allocating() {
    let graph = ring_of_cliques(50, 5, 2, 1).unwrap();
    let (allocations, diameter) = warm_allocations(&Instance::undirected(&graph));

    assert_eq!(allocations, 0);
    assert!(diameter > 10);
}

#[test]
fn a_warm_workspace_repeats_a_weighted_solve_without_allocating() {
    let graph = ring_of_cliques(50, 5, 2, 2).unwrap();
    let mut weights = vec![0; graph.edge_count() as usize];
    fill_weights(&mut weights, 1..=9, 3).unwrap();
    let (allocations, diameter) = warm_allocations(&Instance::weighted_undirected(&graph, &weights).unwrap());

    assert_eq!(allocations, 0);
    assert!(diameter > 20);
}

#[test]
fn a_warm_workspace_repeats_a_directed_solve_without_allocating() {
    let graph = grid_digraph(10, 10).unwrap();
    let (allocations, diameter) = warm_allocations(&Instance::directed(&graph));

    assert_eq!(allocations, 0);
    assert_eq!(diameter, 18);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let (ring, small) = (ring_of_cliques(50, 5, 2, 1).unwrap(), grid(10, 10).unwrap());
    let mut workspace = EccentricityWorkspace::new();
    workspace.solve(&Instance::undirected(&ring)).unwrap();
    let small = Instance::undirected(&small);

    let allocations = allocations_in(|| {
        workspace.solve(&small).unwrap();
    });

    assert_eq!(allocations, 0);
}

#[test]
fn a_warm_workspace_searches_from_more_sources_without_allocating() {
    // A long path needs few searches; a complete graph needs one from every node.
    let (long_path, clique) = (path(100).unwrap(), complete(10).unwrap());
    let mut workspace = EccentricityWorkspace::new();
    workspace.solve(&Instance::undirected(&long_path)).unwrap();
    let clique = Instance::undirected(&clique);

    let allocations = allocations_in(|| {
        workspace.solve(&clique).unwrap();
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.solve(&clique).unwrap().sources().len(), 10);
}
