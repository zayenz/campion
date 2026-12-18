//! Shows that a warm [`DominatorWorkspace`] allocates nothing as the view changes. This
//! binary installs the counting allocator, so it holds only what needs it.

use campion_graph::dominators::{DominatorWorkspace, Instance};
use campion_graph::generators::directed_gnm;
use campion_graph::{Mask, NodeId, View};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// The workspace warms up on a view that reaches little of the graph, so only the room
/// it reserves up front lets the later, larger views run without allocating.
#[test]
fn a_warm_workspace_solves_changing_views_without_allocating() {
    let graph = directed_gnm(2000, 6000, 0).unwrap();
    let root = Instance::new(&graph, NodeId::new(0)).unwrap();
    let mut nodes = Mask::showing_all(graph.node_count());
    let mut edges = Mask::showing_all(graph.edge_count());
    for edge in 0..graph.edge_count() as usize {
        edges.hide(edge);
    }
    let mut workspace = DominatorWorkspace::new();
    workspace.solve(
        &root
            .in_view(View {
                nodes: None,
                edges: Some(&edges),
            })
            .unwrap(),
    );

    for edge in 0..graph.edge_count() as usize {
        edges.show(edge);
    }
    let mut reached = [0; 5];
    let allocations = allocations_in(|| {
        for (round, reached) in (1..).zip(&mut reached) {
            for index in (round..2000).step_by(53) {
                nodes.hide(index);
                edges.hide(index);
            }
            let view = View {
                nodes: Some(&nodes),
                edges: Some(&edges),
            };
            workspace.solve(&root.in_view(view).unwrap());
            *reached = workspace.low_high_order().len();
        }
    });

    assert_eq!(allocations, 0);
    assert!(
        reached.windows(2).all(|pair| pair[0] > pair[1] && pair[1] > 1),
        "{reached:?}"
    );
}
