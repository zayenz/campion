//! Shows that a warm [`PageRankWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{directed_gnm, grid};
use campion_network::pagerank::{PageRankOptions, PageRankWorkspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    // A sparse random digraph, with many dangling nodes.
    let digraph = directed_gnm(500, 1000, 1).unwrap();
    let weights: Vec<f64> = (0..500).map(|node| f64::from(node % 2) / 250.0).collect();
    let options = PageRankOptions {
        personalisation: Some(&weights),
        ..PageRankOptions::default()
    };
    let mut workspace = PageRankWorkspace::new();
    let iterations = workspace.solve((&digraph).into(), &options).unwrap().iterations;

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve((&digraph).into(), &options).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(iterations > 10);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let digraph = directed_gnm(500, 1000, 1).unwrap();
    let small = grid(10, 10).unwrap();
    let options = PageRankOptions::default();
    let mut workspace = PageRankWorkspace::new();
    workspace.solve((&digraph).into(), &options).unwrap();

    let allocations = allocations_in(|| {
        workspace.solve((&small).into(), &options).unwrap();
    });

    assert_eq!(allocations, 0);
}
