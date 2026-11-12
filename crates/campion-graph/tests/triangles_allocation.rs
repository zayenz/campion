//! Shows that a warm [`TriangleWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::SimpleGraph;
use campion_graph::generators::{gnm, ring_of_cliques};
use campion_graph::triangles::TriangleWorkspace;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let graph = SimpleGraph::new(&gnm(2000, 16000, 0).unwrap());
    let mut workspace = TriangleWorkspace::new();
    workspace.solve(&graph);

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(&graph);
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.total() > 0);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let large = SimpleGraph::new(&gnm(2000, 16000, 1).unwrap());
    let small = SimpleGraph::new(&ring_of_cliques(10, 5, 1, 2).unwrap());
    let mut workspace = TriangleWorkspace::new();
    workspace.solve(&large);

    let allocations = allocations_in(|| workspace.solve(&small));

    assert_eq!(allocations, 0);
    assert!(workspace.total() >= 100);
}
