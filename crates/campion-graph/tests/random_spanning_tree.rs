//! The public behaviour of Wilson's random spanning tree.

use std::collections::BTreeMap;

use campion_graph::generators::complete;
use campion_graph::spanning::{DisconnectedGraph, random_spanning_tree};
use campion_graph::{EdgeId, Graph, UnionFind, components};
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

fn graph(nodes: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Returns whether `edges` are a spanning tree of `graph`, in ascending id order.
fn is_spanning_tree(graph: &Graph, edges: &[EdgeId]) -> bool {
    let mut sets = UnionFind::new(graph.node_count());
    edges.len() + 1 == graph.node_count() as usize
        && edges.is_sorted()
        && edges.iter().all(|&edge| {
            let [first, second] = graph.ends(edge);
            sets.union(first, second)
        })
}

#[test]
fn small_graphs_have_their_only_tree() {
    assert_eq!(random_spanning_tree(&graph(0, &[]), 1), Ok(vec![]));
    assert_eq!(random_spanning_tree(&graph(1, &[(0, 0)]), 1), Ok(vec![]));
    assert_eq!(
        random_spanning_tree(&graph(3, &[(1, 1), (2, 1), (0, 1)]), 1),
        Ok(vec![EdgeId::new(1), EdgeId::new(2)])
    );
}

#[test]
fn a_disconnected_graph_is_an_error() {
    assert_eq!(random_spanning_tree(&graph(3, &[(0, 1)]), 1), Err(DisconnectedGraph));
}

#[test]
fn parallel_edges_are_distinct_trees() {
    let graph = graph(2, &[(0, 1), (0, 0), (1, 0)]);

    let chosen: Vec<Vec<EdgeId>> = (0..20)
        .map(|seed| random_spanning_tree(&graph, seed).unwrap())
        .collect();

    assert!(chosen.contains(&vec![EdgeId::new(0)]));
    assert!(chosen.contains(&vec![EdgeId::new(2)]));
}

/// K4 has 16 spanning trees. With 16 000 seeds each is expected 1 000 times, and
/// the test accepts a chi-square statistic below 37.70, its critical value at the
/// 0.001 level with 15 degrees of freedom.
#[test]
fn every_tree_of_k4_is_equally_likely() {
    let graph = complete(4).unwrap();
    let samples = 16_000;

    let mut counts: BTreeMap<Vec<EdgeId>, u32> = BTreeMap::new();
    for seed in 0..samples {
        *counts.entry(random_spanning_tree(&graph, seed).unwrap()).or_default() += 1;
    }

    assert_eq!(counts.len(), 16);
    let expected = samples as f64 / 16.0;
    let statistic: f64 = counts
        .values()
        .map(|&count| (f64::from(count) - expected).powi(2) / expected)
        .sum();
    assert!(statistic < 37.70, "chi-square statistic {statistic}");
}

/// A multigraph with self-loops, parallel edges and isolated nodes.
fn multigraph() -> impl Strategy<Value = Graph> {
    (1..=8_u32).prop_flat_map(|nodes| vec((0..nodes, 0..nodes), 0..=16).prop_map(move |ends| graph(nodes, &ends)))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_result_is_a_spanning_tree_that_repeats_per_seed(graph in multigraph(), seed in any::<u64>()) {
        let tree = random_spanning_tree(&graph, seed);

        if components(&graph).count == 1 {
            let tree = tree.unwrap();
            prop_assert!(is_spanning_tree(&graph, &tree), "{tree:?} of {:?}", graph.edges());
            prop_assert_eq!(random_spanning_tree(&graph, seed), Ok(tree));
        } else {
            prop_assert_eq!(tree, Err(DisconnectedGraph));
        }
    }
}
