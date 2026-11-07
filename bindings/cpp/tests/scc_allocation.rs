//! Shows that a warm `SccWorkspace` allocates nothing for a digraph with no more
//! nodes, whether or not it has a cycle. This binary installs the counting
//! allocator, so it holds only what needs it.

use campion_ffi::graph::ffi::{Digraph, SccWorkspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Returns a path through `node_count` nodes, closed into a cycle if `is_closed`.
fn path(node_count: u32, is_closed: bool) -> Box<Digraph> {
    let mut sources: Vec<u32> = (0..node_count - 1).collect();
    let mut targets: Vec<u32> = (1..node_count).collect();
    if is_closed {
        sources.push(node_count - 1);
        targets.push(0);
    }
    let Ok(graph) = Digraph::create(node_count, &sources, &targets) else {
        panic!("a path is a digraph");
    };
    graph
}

#[test]
fn a_warm_workspace_allocates_nothing() {
    // Warmed on a path, which has no cycle, so the cycle buffer is still empty.
    let mut workspace = SccWorkspace::create();
    assert!(workspace.solve(&path(32, false)).is_ok());

    let shapes = [path(32, true), path(32, false), path(5, true), path(5, false)];
    let allocations = allocations_in(|| {
        for _ in 0..3 {
            for shape in &shapes {
                assert!(workspace.solve(shape).is_ok());
            }
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.count(), 5);
    assert_eq!(workspace.topological_order(), [0, 1, 2, 3, 4]);
}
