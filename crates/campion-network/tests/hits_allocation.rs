//! Shows that a warm [`HitsWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::directed_gnm;
use campion_network::hits::{HitsOptions, HitsWorkspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let digraph = directed_gnm(500, 4000, 1).unwrap();
    let options = HitsOptions::default();
    let mut workspace = HitsWorkspace::new();
    let iterations = workspace.solve((&digraph).into(), &options).unwrap().iterations;

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve((&digraph).into(), &options).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(iterations > 5);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let digraph = directed_gnm(500, 4000, 1).unwrap();
    let small = directed_gnm(100, 400, 2).unwrap();
    let options = HitsOptions::default();
    let mut workspace = HitsWorkspace::new();
    workspace.solve((&digraph).into(), &options).unwrap();

    let allocations = allocations_in(|| {
        workspace.solve((&small).into(), &options).unwrap();
    });

    assert_eq!(allocations, 0);
}
