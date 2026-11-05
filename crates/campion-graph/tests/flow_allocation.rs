//! Shows that a warm [`FlowWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::flow::{FlowStatus, FlowWorkspace, Instance};
use campion_graph::generators::{directed_gnm, fill_weights, gnm};
use campion_graph::{Digraph, NodeId};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn capacities(edge_count: u32, seed: u64) -> Vec<i64> {
    let mut capacities = vec![0; edge_count as usize];
    fill_weights(&mut capacities, 1..=100, seed).unwrap();
    capacities
}

fn first_and_last(graph: &Digraph) -> (NodeId, NodeId) {
    (NodeId::new(0), NodeId::new(graph.node_count() - 1))
}

#[test]
fn a_warm_workspace_repeats_a_directed_solve_without_allocating() {
    let graph = directed_gnm(200, 1500, 0).unwrap();
    let capacities = capacities(graph.edge_count(), 1);
    let (source, sink) = first_and_last(&graph);
    let mut workspace = FlowWorkspace::new();
    workspace.maximum_flow(&Instance::directed(&graph, &capacities, source, sink).unwrap());

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.maximum_flow(&Instance::directed(&graph, &capacities, source, sink).unwrap());
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.phases() > 0);
}

#[test]
fn a_warm_workspace_repeats_an_undirected_solve_without_allocating() {
    let graph = gnm(200, 800, 2).unwrap();
    let capacities = capacities(graph.edge_count(), 3);
    let (source, sink) = (NodeId::new(0), NodeId::new(199));
    let mut workspace = FlowWorkspace::new();
    workspace.maximum_flow(&Instance::undirected(&graph, &capacities, source, sink).unwrap());

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace.maximum_flow(&Instance::undirected(&graph, &capacities, source, sink).unwrap());
        }
    });

    assert_eq!(allocations, 0);
    assert!(workspace.phases() > 0);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let large = directed_gnm(300, 2000, 4).unwrap();
    let large_capacities = capacities(large.edge_count(), 5);
    let small = directed_gnm(50, 200, 6).unwrap();
    let small_capacities = capacities(small.edge_count(), 7);
    let (source, sink) = first_and_last(&large);
    let mut workspace = FlowWorkspace::new();
    workspace.maximum_flow(&Instance::directed(&large, &large_capacities, source, sink).unwrap());

    let (source, sink) = first_and_last(&small);
    let allocations = allocations_in(|| {
        workspace.maximum_flow(&Instance::directed(&small, &small_capacities, source, sink).unwrap());
    });

    assert_eq!(allocations, 0);
}

/// A dense graph has short paths, so its solve alone would leave the path buffer far
/// smaller than the second graph needs.
#[test]
fn a_warm_workspace_takes_a_smaller_graph_with_a_longer_path_without_allocating() {
    let dense = directed_gnm(300, 6000, 8).unwrap();
    let dense_capacities = capacities(dense.edge_count(), 9);
    let targets: Vec<u32> = (1..200).collect();
    let chain = Digraph::from_edges(200, &(0..199).collect::<Vec<u32>>(), &targets).unwrap();
    let chain_capacities = vec![1; targets.len()];
    let (source, sink) = first_and_last(&dense);
    let mut workspace = FlowWorkspace::new();
    workspace.maximum_flow(&Instance::directed(&dense, &dense_capacities, source, sink).unwrap());

    let (source, sink) = first_and_last(&chain);
    let allocations = allocations_in(|| {
        workspace.maximum_flow(&Instance::directed(&chain, &chain_capacities, source, sink).unwrap());
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.value(), 1);
}

#[test]
fn a_warm_workspace_takes_other_terminals_without_allocating() {
    let graph = directed_gnm(200, 1500, 10).unwrap();
    let capacities = capacities(graph.edge_count(), 11);
    let mut workspace = FlowWorkspace::new();
    workspace.maximum_flow(&Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(1)).unwrap());

    let allocations = allocations_in(|| {
        for sink in 2..50 {
            let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(sink)).unwrap();
            workspace.maximum_flow(&instance);
        }
    });

    assert_eq!(allocations, 0);
}

/// An infeasible solve stops early, and still leaves every buffer ready.
#[test]
fn an_infeasible_solve_warms_up_the_workspace_for_a_feasible_one() {
    let graph = directed_gnm(200, 1500, 12).unwrap();
    let finite = capacities(graph.edge_count(), 13);
    let infinite = vec![i64::MAX; finite.len()];
    let (source, sink) = first_and_last(&graph);
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(&Instance::directed(&graph, &infinite, source, sink).unwrap());
    assert_eq!(status, FlowStatus::Infeasible);

    let allocations = allocations_in(|| {
        workspace.maximum_flow(&Instance::directed(&graph, &finite, source, sink).unwrap());
        workspace.maximum_flow(&Instance::directed(&graph, &infinite, source, sink).unwrap());
        workspace.maximum_flow(&Instance::directed(&graph, &finite, source, sink).unwrap());
    });

    assert_eq!(allocations, 0);
    assert!(workspace.phases() > 0);
}
