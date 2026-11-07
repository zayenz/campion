//! Shows that a warm `MatchingWorkspace` allocates nothing, even after a refused
//! split. This binary installs the counting allocator, so it holds only what needs
//! it.

use campion_ffi::graph::ffi::{Graph, MatchingWorkspace, SidesError};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_refused_split_keeps_the_workspace_warm() {
    // A star with its centre on the left.
    let leaves: Vec<u32> = (1..32).collect();
    let Ok(graph) = Graph::create(32, &vec![0; leaves.len()], &leaves) else {
        panic!("a star is a graph");
    };
    let mut is_right = vec![true; 32];
    is_right[0] = false;
    let mut workspace = MatchingWorkspace::create();
    assert!(workspace.maximum_bipartite_matching(&graph, &is_right).is_ok());

    let all_left = vec![false; 32];
    let allocations = allocations_in(|| {
        for _ in 0..3 {
            assert!(matches!(
                workspace.maximum_bipartite_matching(&graph, &is_right[..31]),
                Err(SidesError::FlagCount)
            ));
            assert!(workspace.maximum_bipartite_matching(&graph, &is_right).is_ok());
            assert!(matches!(
                workspace.maximum_bipartite_matching(&graph, &all_left),
                Err(SidesError::EdgeInsideSide)
            ));
            assert!(workspace.maximum_bipartite_matching(&graph, &is_right).is_ok());
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.edges().len(), 1);
}
