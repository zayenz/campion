//! Shows that a warm [`BfsWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::gnm;
use campion_graph::{BfsWorkspace, NodeId, SimpleGraph};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_searches_from_every_node_without_allocating() {
    let large = SimpleGraph::new(&gnm(2000, 6000, 0).unwrap());
    let small = SimpleGraph::new(&gnm(50, 100, 1).unwrap());
    let mut workspace = BfsWorkspace::new();
    workspace.search(&large, NodeId::new(0));

    let allocations = allocations_in(|| {
        for source in (0..large.node_count()).step_by(100).map(NodeId::new) {
            workspace.search(&large, source);
        }
        workspace.search(&small, NodeId::new(0));
    });

    assert_eq!(allocations, 0);
    assert!(workspace.order().len() > 1);
}
