//! Shows that a warm [`DiameterWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::SimpleGraph;
use campion_graph::generators::{grid, ring_of_cliques};
use campion_network::diameter::DiameterWorkspace;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    // A long, thin ring, on which iFUB searches from many nodes and logs them.
    let ring = SimpleGraph::new(&ring_of_cliques(200, 5, 2, 1).unwrap());
    let mut workspace = DiameterWorkspace::new();
    let length = workspace.solve(&ring).unwrap().length;

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(&ring).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(length > 50);
    assert!(workspace.solve(&ring).unwrap().certificate.eccentricities.len() > 1);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let ring = SimpleGraph::new(&ring_of_cliques(200, 5, 2, 1).unwrap());
    let small = SimpleGraph::new(&grid(10, 10).unwrap());
    let mut workspace = DiameterWorkspace::new();
    workspace.solve(&ring).unwrap();

    let allocations = allocations_in(|| {
        workspace.solve(&small).unwrap();
    });

    assert_eq!(allocations, 0);
}
