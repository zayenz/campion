//! Triangle counts, clustering and transitivity against oracles written from the
//! definitions, on multigraphs and digraphs, and under relabelling.

use campion_graph::triangles::{self, Clustering};
use campion_graph::{Digraph, Graph, Ratio, SimpleGraph, brute_force};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The most two average clusterings may differ when they sum the same values in another
/// order: each is a mean of at most 12 values in [0, 1], so rounding moves it by a few
/// units in the last place.
const AVERAGE_TOLERANCE: f64 = 1e-12;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely.
fn multigraph_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=4 * nodes as usize);
        (Just(nodes), pairs)
    })
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Vec<(u32, u32)> {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

fn mean(values: &[Ratio]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().map(|value| value.to_f64()).sum::<f64>() / values.len() as f64
}

/// Checks the clustering of `graph` against the oracles.
fn check_clustering(clustering: &Clustering, graph: &Graph) -> Result<(), TestCaseError> {
    let local = brute_force::local_clustering(graph);
    prop_assert!((clustering.average - mean(&local)).abs() <= AVERAGE_TOLERANCE);
    prop_assert_eq!(&clustering.local, &local);
    prop_assert_eq!(clustering.transitivity, brute_force::transitivity(graph));
    Ok(())
}

fn ratio(numerator: i128, denominator: i128) -> Ratio {
    Ratio::new(numerator, denominator).unwrap()
}

#[test]
fn loops_and_parallel_edges_change_no_count() {
    let plain = graph(4, &[(0, 1), (1, 2), (2, 0), (2, 3)]);
    let noisy = graph(4, &[(0, 1), (1, 0), (1, 2), (2, 2), (2, 0), (0, 2), (2, 3), (3, 3)]);

    let counts = triangles::count(&SimpleGraph::new(&noisy));
    assert_eq!(counts, triangles::count(&SimpleGraph::new(&plain)));
    assert_eq!(counts.per_node, [1, 1, 1, 0]);
    assert_eq!(counts.total, 1);
}

#[test]
fn a_complete_graph_has_every_triple() {
    let complete = graph(
        5,
        &[
            (0, 1),
            (0, 2),
            (0, 3),
            (0, 4),
            (1, 2),
            (1, 3),
            (1, 4),
            (2, 3),
            (2, 4),
            (3, 4),
        ],
    );
    let simple = SimpleGraph::new(&complete);

    let counts = triangles::count(&simple);
    assert_eq!(counts.per_node, [6; 5]);
    assert_eq!(counts.total, 10);
    let clustering = triangles::clustering(&simple);
    assert_eq!(clustering.local, [Ratio::from_integer(1); 5]);
    assert_eq!(clustering.average, 1.0);
    assert_eq!(clustering.transitivity, Ratio::from_integer(1));
}

#[test]
fn a_node_of_degree_below_two_has_clustering_zero() {
    // A triangle with a pendant node 3 on node 2, and node 4 alone with a self-loop.
    let pendant = graph(5, &[(0, 1), (1, 2), (2, 0), (2, 3), (4, 4)]);
    let clustering = triangles::clustering(&SimpleGraph::new(&pendant));

    let zero = Ratio::from_integer(0);
    assert_eq!(
        clustering.local,
        [Ratio::from_integer(1), Ratio::from_integer(1), ratio(1, 3), zero, zero]
    );
    assert_eq!(clustering.transitivity, ratio(3, 5));
    assert_eq!(clustering.local[2].to_f64(), 1.0 / 3.0);
}

#[test]
fn a_graph_without_nodes_has_no_triangles_and_clustering_zero() {
    let empty = SimpleGraph::new(&graph(0, &[]));

    assert_eq!(triangles::count(&empty).total, 0);
    let clustering = triangles::clustering(&empty);
    assert!(clustering.local.is_empty());
    assert_eq!(clustering.average, 0.0);
    assert_eq!(clustering.transitivity, Ratio::from_integer(0));
}

#[test]
fn a_digraph_counts_the_underlying_undirected_graph() {
    // A directed cycle 0 → 1 → 2 → 0, with opposite edges between 0 and 1, and a loop.
    let cycle = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 0), (2, 2)]);

    let counts = triangles::count(&SimpleGraph::underlying(&cycle));
    assert_eq!(counts.per_node, [1, 1, 1]);
    assert_eq!(counts.total, 1);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn graph_counts_match_the_node_iterator_and_the_oracle((nodes, pairs) in multigraph_pairs(12)) {
        let graph = graph(nodes, &pairs);
        let simple = SimpleGraph::new(&graph);

        let counts = triangles::count(&simple);
        prop_assert_eq!(&counts, &triangles::count_by_node_iterator(&simple));
        prop_assert_eq!(&counts, &brute_force::triangle_counts(&graph));
    }

    #[test]
    fn digraph_counts_match_the_node_iterator_and_the_oracle((nodes, pairs) in multigraph_pairs(12)) {
        let simple = SimpleGraph::underlying(&digraph(nodes, &pairs));

        let counts = triangles::count(&simple);
        prop_assert_eq!(&counts, &triangles::count_by_node_iterator(&simple));
        prop_assert_eq!(&counts, &brute_force::triangle_counts(&graph(nodes, &pairs)));
    }

    #[test]
    fn graph_clustering_matches_the_oracles((nodes, pairs) in multigraph_pairs(12)) {
        let graph = graph(nodes, &pairs);

        check_clustering(&triangles::clustering(&SimpleGraph::new(&graph)), &graph)?;
    }

    #[test]
    fn digraph_clustering_matches_the_oracles((nodes, pairs) in multigraph_pairs(12)) {
        let clustering = triangles::clustering(&SimpleGraph::underlying(&digraph(nodes, &pairs)));

        check_clustering(&clustering, &graph(nodes, &pairs))?;
    }

    /// Counts, local clustering and transitivity move exactly with the nodes. The
    /// average sums in node-id order, so it agrees within the tolerance.
    #[test]
    fn relabelling_permutes_the_results((nodes, pairs) in multigraph_pairs(12), salt: u64) {
        let new_ids = shuffled(nodes as usize, salt);
        let before = SimpleGraph::new(&graph(nodes, &pairs));
        let after = SimpleGraph::new(&graph(nodes, &relabelled(&pairs, &new_ids)));

        let (counts_before, counts_after) = (triangles::count(&before), triangles::count(&after));
        let (clustering_before, clustering_after) = (triangles::clustering(&before), triangles::clustering(&after));
        for (node, &new_id) in new_ids.iter().enumerate() {
            prop_assert_eq!(counts_after.per_node[new_id], counts_before.per_node[node]);
            prop_assert_eq!(clustering_after.local[new_id], clustering_before.local[node]);
        }
        prop_assert_eq!(counts_after.total, counts_before.total);
        prop_assert_eq!(clustering_after.transitivity, clustering_before.transitivity);
        prop_assert!((clustering_after.average - clustering_before.average).abs() <= AVERAGE_TOLERANCE);
    }
}
