//! Shows that a warm [`EigenvectorWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{gnm, grid};
use campion_network::eigenvector::{EigenvectorOptions, EigenvectorWorkspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    // A random graph dense enough to be connected.
    let graph = gnm(500, 5000, 1).unwrap();
    let options = EigenvectorOptions::default();
    let mut workspace = EigenvectorWorkspace::new();
    let iterations = workspace.solve((&graph).into(), &options).unwrap().iterations;

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve((&graph).into(), &options).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(iterations > 10);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let graph = gnm(500, 5000, 1).unwrap();
    let small = grid(10, 10).unwrap();
    let options = EigenvectorOptions::default();
    let mut workspace = EigenvectorWorkspace::new();
    workspace.solve((&graph).into(), &options).unwrap();

    let allocations = allocations_in(|| {
        workspace.solve((&small).into(), &options).unwrap();
    });

    assert_eq!(allocations, 0);
}
