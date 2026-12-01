//! The public behaviour of the minimum 1-tree.

use campion_core::Cost;
use campion_graph::brute_force;
use campion_graph::spanning::{ForestError, OneTree, OneTreeError, minimum_one_tree};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

const ABSENT: i64 = <i64 as Cost>::INFINITY;

fn graph(nodes: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn one_tree(ids: &[u32], weight: i64) -> OneTree<i64> {
    OneTree {
        edges: ids.iter().copied().map(EdgeId::new).collect(),
        weight,
    }
}

const SPECIAL: NodeId = NodeId::new(0);

#[test]
fn the_special_node_keeps_its_two_cheapest_edges_and_ties_go_by_id() {
    // Node 0 meets every other node; the others form the path 1-2-3.
    let graph = graph(4, &[(0, 1), (0, 2), (0, 3), (1, 2), (2, 3)]);

    assert_eq!(
        minimum_one_tree(&graph, &[3, 1, 2, 7, 7], SPECIAL),
        Ok(one_tree(&[1, 2, 3, 4], 17))
    );
    assert_eq!(
        minimum_one_tree(&graph, &[2, 2, 2, 0, 0], SPECIAL),
        Ok(one_tree(&[0, 1, 3, 4], 4))
    );
}

#[test]
fn two_parallel_edges_make_a_one_tree_of_two_nodes() {
    let graph = graph(2, &[(0, 1), (1, 1), (0, 1), (0, 1)]);

    assert_eq!(
        minimum_one_tree(&graph, &[5, -9, 4, 6], SPECIAL),
        Ok(one_tree(&[0, 2], 9))
    );
}

#[test]
fn a_graph_without_a_one_tree_is_an_error() {
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);
    assert_eq!(
        minimum_one_tree(&star, &[1_i64, 1, 1], NodeId::new(1)),
        Err(OneTreeError::TooFewSpecialEdges)
    );
    assert_eq!(
        minimum_one_tree(&star, &[1_i64, 1, 1], SPECIAL),
        Err(OneTreeError::Disconnected)
    );

    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0), (0, 0)]);
    assert_eq!(
        minimum_one_tree(&triangle, &[1, 1, ABSENT, 1], SPECIAL),
        Err(OneTreeError::TooFewSpecialEdges)
    );
    assert_eq!(
        minimum_one_tree(&graph(1, &[(0, 0)]), &[1_i64], SPECIAL),
        Err(OneTreeError::TooFewSpecialEdges)
    );
}

#[test]
fn bad_input_is_refused() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);

    assert_eq!(
        minimum_one_tree(&triangle, &[1_i64, 1, 1], NodeId::new(3)),
        Err(OneTreeError::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        minimum_one_tree(&triangle, &[1_i64, 1], SPECIAL),
        Err(OneTreeError::Invalid(ForestError::WeightCount { edges: 3, weights: 2 }))
    );
    assert_eq!(
        minimum_one_tree(&triangle, &[1, i64::MAX - 1, 1], SPECIAL),
        Err(OneTreeError::Invalid(ForestError::Overflow))
    );
}

/// A multigraph with a special node, self-loops, parallel edges, ties and the
/// occasional infinite edge.
fn weighted_graph() -> impl Strategy<Value = (Graph, Vec<i64>, NodeId)> {
    (2..=6_u32).prop_flat_map(|nodes| {
        let weight = prop_oneof![9 => -3..=3_i64, 1 => Just(ABSENT)];
        (vec((0..nodes, 0..nodes, weight), 3..=12), 0..nodes).prop_map(move |(edges, special)| {
            let ends: Vec<(u32, u32)> = edges.iter().map(|&(first, second, _)| (first, second)).collect();
            let weights = edges.iter().map(|&(_, _, weight)| weight).collect();
            (graph(nodes, &ends), weights, NodeId::new(special))
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_weight_matches_the_oracle((graph, weights, special) in weighted_graph()) {
        let oracle = brute_force::minimum_one_tree_weight(&graph, &weights, special).unwrap();

        match minimum_one_tree(&graph, &weights, special) {
            Ok(found) => {
                prop_assert_eq!(Some(found.weight), oracle);
                prop_assert_eq!(found.edges.len(), graph.node_count() as usize);
            }
            Err(error) => {
                prop_assert!(matches!(error, OneTreeError::TooFewSpecialEdges | OneTreeError::Disconnected));
                prop_assert_eq!(oracle, None);
            }
        }
    }
}
