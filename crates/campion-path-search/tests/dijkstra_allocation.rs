//! Shows that a warm [`DijkstraWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::generators::{directed_gnm, fill_weights, gnm};
use campion_graph::{Digraph, NodeId};
use campion_path_search::dijkstra::DijkstraWorkspace;
use campion_path_search::single_source::Instance;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn weights(edges: u32, seed: u64) -> Vec<i64> {
    let mut weights = vec![0; edges as usize];
    fill_weights(&mut weights, 0..=1000, seed).unwrap();
    weights
}

fn large_digraph() -> (Digraph, Vec<i64>) {
    let graph = directed_gnm(2000, 8000, 0).unwrap();
    let weights = weights(graph.edge_count(), 1);
    (graph, weights)
}

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let (graph, weights) = large_digraph();
    let mut workspace = DijkstraWorkspace::new();
    workspace
        .solve(&Instance::directed(&graph, &weights, NodeId::new(0)).unwrap())
        .unwrap();

    let allocations = allocations_in(|| {
        for _ in 0..5 {
            workspace
                .solve(&Instance::directed(&graph, &weights, NodeId::new(0)).unwrap())
                .unwrap();
        }
    });

    assert_eq!(allocations, 0);
    let reached = workspace
        .distances()
        .iter()
        .filter(|&&distance| distance < i64::MAX)
        .count();
    assert!(reached > 1000, "only {reached} nodes reached");
}

/// Node 0 reaches each of 40 middle nodes and, by heavy arcs, each of 40 far nodes, and
/// every middle node has an arc to every far node. With `improving`, the middle nodes
/// settle in order and each one shortens the way to every far node, so the heap fills
/// with stale copies. Otherwise only the first middle node improves on the heavy arcs.
fn stale_copies(improving: bool) -> (Digraph, Vec<i64>) {
    const MIDDLE: u32 = 40;
    const FAR: u32 = 40;
    let middle = 1..=MIDDLE;
    let far = MIDDLE + 1..=MIDDLE + FAR;
    let mut sources = Vec::new();
    let mut targets = Vec::new();
    let mut weights = Vec::new();
    for node in middle.clone().chain(far.clone()) {
        sources.push(0);
        targets.push(node);
        weights.push(if middle.contains(&node) {
            i64::from(node)
        } else {
            1_000_000
        });
    }
    for from in middle {
        for to in far.clone() {
            sources.push(from);
            targets.push(to);
            weights.push(if improving {
                10_000 - 2 * i64::from(from)
            } else {
                10_000
            });
        }
    }
    let graph = Digraph::from_edges(MIDDLE + FAR + 1, &sources, &targets).unwrap();
    (graph, weights)
}

/// The peak number of copies in the heap depends on the weights, so only the reservation
/// for every arc keeps new weights from allocating.
#[test]
fn a_warm_workspace_takes_new_weights_without_allocating() {
    let (graph, few_copies) = stale_copies(false);
    let (_, many_copies) = stale_copies(true);
    let mut workspace = DijkstraWorkspace::new();
    workspace
        .solve(&Instance::directed(&graph, &few_copies, NodeId::new(0)).unwrap())
        .unwrap();

    let allocations = allocations_in(|| {
        workspace
            .solve(&Instance::directed(&graph, &many_copies, NodeId::new(0)).unwrap())
            .unwrap();
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.distances()[41], 10_000 - 40);
}

#[test]
fn a_warm_workspace_solves_a_smaller_instance_without_allocating() {
    let (graph, weights) = large_digraph();
    let small = directed_gnm(50, 200, 2).unwrap();
    let small_weights = self::weights(small.edge_count(), 3);
    let mut workspace = DijkstraWorkspace::new();
    workspace
        .solve(&Instance::directed(&graph, &weights, NodeId::new(0)).unwrap())
        .unwrap();

    let allocations = allocations_in(|| {
        workspace
            .solve(&Instance::directed(&small, &small_weights, NodeId::new(0)).unwrap())
            .unwrap();
    });

    assert_eq!(allocations, 0);
}

/// An undirected edge gives two arcs to search, so half as many edges as the digraph
/// leave the workspace no more arcs.
#[test]
fn a_warm_workspace_solves_an_undirected_instance_of_no_more_arcs_without_allocating() {
    let (graph, weights) = large_digraph();
    let undirected = gnm(2000, 4000, 4).unwrap();
    let undirected_weights = self::weights(undirected.edge_count(), 5);
    let mut workspace = DijkstraWorkspace::new();
    workspace
        .solve(&Instance::directed(&graph, &weights, NodeId::new(0)).unwrap())
        .unwrap();

    let allocations = allocations_in(|| {
        workspace
            .solve(&Instance::undirected(&undirected, &undirected_weights, NodeId::new(0)).unwrap())
            .unwrap();
    });

    assert_eq!(allocations, 0);
}
