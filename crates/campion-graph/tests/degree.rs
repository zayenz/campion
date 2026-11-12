//! Degree statistics and assortativity against oracles written from the definitions,
//! on multigraphs, and under relabelling.

use campion_graph::degree::{self, AssortativityError, DegreeStatistics};
use campion_graph::{Digraph, Graph, Ratio, SimpleDigraph, SimpleGraph, brute_force};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely.
fn multigraph_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize);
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

/// Checks that relabelling moved each node's degree to its new id and changed nothing
/// else.
fn check_permuted(before: &DegreeStatistics, after: &DegreeStatistics, new_ids: &[usize]) -> Result<(), TestCaseError> {
    for (node, &degree) in before.degrees.iter().enumerate() {
        prop_assert_eq!(after.degrees[new_ids[node]], degree);
    }
    prop_assert_eq!(&after.histogram, &before.histogram);
    prop_assert_eq!(after.summary, before.summary);
    Ok(())
}

fn ratio(numerator: i128, denominator: i128) -> Ratio {
    Ratio::new(numerator, denominator).unwrap()
}

#[test]
fn loops_and_parallel_edges_count_nothing_extra() {
    let path = graph(4, &[(0, 1), (1, 0), (1, 2), (2, 2), (2, 3)]);
    let statistics = degree::statistics(&SimpleGraph::new(&path));

    assert_eq!(statistics.degrees, [1, 2, 2, 1]);
    assert_eq!(statistics.histogram, [0, 2, 2]);
    let summary = statistics.summary.unwrap();
    assert_eq!((summary.minimum, summary.maximum, summary.mean), (1, 2, ratio(3, 2)));
}

#[test]
fn a_path_is_disassortative() {
    let path = graph(4, &[(0, 1), (1, 2), (2, 3)]);

    assert_eq!(degree::assortativity(&SimpleGraph::new(&path)), Ok(ratio(-1, 2)));
}

#[test]
fn a_digraph_counts_each_direction_apart() {
    let graph = digraph(3, &[(0, 1), (0, 1), (0, 2), (1, 1), (2, 0)]);
    let simple = SimpleDigraph::new(&graph);

    assert_eq!(degree::out_statistics(&simple).degrees, [2, 0, 1]);
    assert_eq!(degree::in_statistics(&simple).degrees, [1, 1, 1]);
}

#[test]
fn a_graph_without_nodes_has_no_summary() {
    let empty = SimpleGraph::new(&graph(0, &[]));
    let statistics = degree::statistics(&empty);

    assert!(statistics.degrees.is_empty());
    assert!(statistics.histogram.is_empty());
    assert_eq!(statistics.summary, None);
    assert_eq!(degree::assortativity(&empty), Err(AssortativityError::Undefined));
}

#[test]
fn a_regular_graph_has_no_assortativity() {
    let cycle = graph(4, &[(0, 1), (1, 2), (2, 3), (3, 0), (3, 0), (1, 1)]);

    assert_eq!(
        degree::assortativity(&SimpleGraph::new(&cycle)),
        Err(AssortativityError::Undefined)
    );
}

#[test]
fn assortativity_converts_to_f64() {
    let path = graph(4, &[(0, 1), (1, 2), (2, 3)]);

    assert_eq!(degree::assortativity(&SimpleGraph::new(&path)).unwrap().to_f64(), -0.5);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn graph_statistics_match_the_oracle((nodes, pairs) in multigraph_pairs(12)) {
        let graph = graph(nodes, &pairs);
        let simple = SimpleGraph::new(&graph);

        prop_assert_eq!(degree::statistics(&simple), brute_force::degree_statistics(&graph));
        prop_assert_eq!(degree::assortativity(&simple).ok(), brute_force::degree_assortativity(&graph));
    }

    #[test]
    fn digraph_statistics_match_the_oracle((nodes, pairs) in multigraph_pairs(12)) {
        let graph = digraph(nodes, &pairs);
        let simple = SimpleDigraph::new(&graph);

        prop_assert_eq!(degree::out_statistics(&simple), brute_force::out_degree_statistics(&graph));
        prop_assert_eq!(degree::in_statistics(&simple), brute_force::in_degree_statistics(&graph));
    }

    #[test]
    fn relabelling_permutes_graph_degrees((nodes, pairs) in multigraph_pairs(12), salt: u64) {
        let new_ids = shuffled(nodes as usize, salt);
        let before = SimpleGraph::new(&graph(nodes, &pairs));
        let after = SimpleGraph::new(&graph(nodes, &relabelled(&pairs, &new_ids)));

        check_permuted(&degree::statistics(&before), &degree::statistics(&after), &new_ids)?;
        prop_assert_eq!(degree::assortativity(&after), degree::assortativity(&before));
    }

    #[test]
    fn relabelling_permutes_digraph_degrees((nodes, pairs) in multigraph_pairs(12), salt: u64) {
        let new_ids = shuffled(nodes as usize, salt);
        let before = SimpleDigraph::new(&digraph(nodes, &pairs));
        let after = SimpleDigraph::new(&digraph(nodes, &relabelled(&pairs, &new_ids)));

        check_permuted(&degree::out_statistics(&before), &degree::out_statistics(&after), &new_ids)?;
        check_permuted(&degree::in_statistics(&before), &degree::in_statistics(&after), &new_ids)?;
    }
}
