//! Shows that a warm [`SccWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::directed_gnm;
use campion_graph::scc::SccWorkspace;
use campion_graph::{Digraph, Mask, View};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    // Twice as many edges as nodes leave a large component and many small ones.
    let graph = directed_gnm(2000, 4000, 0).unwrap();
    let mut workspace = SccWorkspace::new();
    workspace.solve(&graph);

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.solve(&graph);
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.count() > 1);
    assert!(!workspace.cycle().is_empty());
}

/// The first graph is shallow, so only the reservation up front gives the search's
/// stacks room for the second, which is a single path, and for its cycle.
#[test]
fn a_warm_workspace_takes_a_deeper_graph_of_no_more_nodes_without_allocating() {
    let shallow = Digraph::from_edges(1000, &[], &[]).unwrap();
    let nodes: Vec<u32> = (0..1000).collect();
    let successors: Vec<u32> = nodes.iter().map(|node| (node + 1) % 1000).collect();
    let ring = Digraph::from_edges(1000, &nodes, &successors).unwrap();
    let mut workspace = SccWorkspace::new();
    workspace.solve(&shallow);

    let allocations = allocations_in(|| workspace.solve(&ring));

    assert_eq!(allocations, 0);
    assert_eq!(workspace.cycle().len(), 1000);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let large = directed_gnm(2000, 4000, 1).unwrap();
    let small = directed_gnm(50, 200, 2).unwrap();
    let mut workspace = SccWorkspace::new();
    workspace.solve(&large);

    let allocations = allocations_in(|| workspace.solve(&small));

    assert_eq!(allocations, 0);
}

#[test]
fn a_warm_workspace_solves_a_view_without_allocating() {
    let graph = directed_gnm(2000, 4000, 3).unwrap();
    let mut nodes = Mask::showing_all(graph.node_count());
    let mut edges = Mask::showing_all(graph.edge_count());
    for index in (0..2000).step_by(7) {
        nodes.hide(index);
        edges.hide(index);
    }
    let view = View {
        nodes: Some(&nodes),
        edges: Some(&edges),
    };
    let mut workspace = SccWorkspace::new();
    workspace.solve(&graph);

    let allocations = allocations_in(|| workspace.solve_in(&graph, view).unwrap());

    assert_eq!(allocations, 0);
}
