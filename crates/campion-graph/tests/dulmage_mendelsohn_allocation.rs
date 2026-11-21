//! Shows that a warm [`DecompositionWorkspace`] allocates nothing. This binary installs
//! the counting allocator, so it holds only what needs it.

use campion_graph::dulmage_mendelsohn::DecompositionWorkspace;
use campion_graph::generators::{RandomBipartite, random_bipartite};
use campion_graph::matching::MatchingWorkspace;
use campion_graph::{Mask, View};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The use of a propagator: the graph stays fixed, each round hides more values and
/// edges, and the matching is repaired before the decomposition.
#[test]
fn a_warm_workspace_decomposes_shrinking_views_without_allocating() {
    let RandomBipartite { graph, sides } = random_bipartite(500, 500, 1500, 0).unwrap();
    let mut values = Mask::showing_all(graph.node_count());
    let mut edges = Mask::showing_all(graph.edge_count());
    let mut matching = MatchingWorkspace::new();
    let mut workspace = DecompositionWorkspace::new();
    matching.maximum_bipartite(&graph, &sides).unwrap();
    workspace
        .decompose_in(&graph, &sides, View::ALL, matching.mates())
        .unwrap();

    let allocations = allocations_in(|| {
        for round in 0..5 {
            for value in (500 + round..1000).step_by(97) {
                values.hide(value);
            }
            for edge in (round..1500).step_by(89) {
                edges.hide(edge);
            }
            let view = View {
                nodes: Some(&values),
                edges: Some(&edges),
            };
            matching.repair(&graph, &sides, view).unwrap();
            workspace.decompose_in(&graph, &sides, view, matching.mates()).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    let memberships = workspace.in_some_maximum_matching();
    assert!(workspace.block_count() > 1);
    assert!(memberships.contains(&Some(false)));
    assert!(memberships.contains(&None));
}

#[test]
fn a_warm_workspace_decomposes_a_smaller_graph_without_allocating() {
    let large = random_bipartite(300, 300, 800, 1).unwrap();
    let small = random_bipartite(50, 40, 120, 2).unwrap();
    let mut matching = MatchingWorkspace::new();
    let mut workspace = DecompositionWorkspace::new();
    matching.maximum_bipartite(&large.graph, &large.sides).unwrap();
    workspace
        .decompose_in(&large.graph, &large.sides, View::ALL, matching.mates())
        .unwrap();
    matching.maximum_bipartite(&small.graph, &small.sides).unwrap();

    let allocations = allocations_in(|| {
        workspace
            .decompose_in(&small.graph, &small.sides, View::ALL, matching.mates())
            .unwrap();
    });

    assert_eq!(allocations, 0);
}
