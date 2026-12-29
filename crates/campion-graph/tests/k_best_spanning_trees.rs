//! The public behaviour of k-best spanning trees and their oracle.

use campion_core::Lex;
use campion_graph::brute_force::{self, BruteForceError, MAX_EDGES};
use campion_graph::generators::{complete, fill_weights, gnm};
use campion_graph::spanning::{Forest, ForestError, k_best_spanning_trees, minimum_spanning_forest};
use campion_graph::{EdgeId, Graph, components};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const ABSENT: i64 = i64::MAX;

/// More trees than any instance here has.
const ALL: usize = usize::MAX;

/// The largest magnitude that a graph of three nodes accepts.
const THREE_NODE_LIMIT: i64 = (1 << 57) - 1;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn graph(nodes: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn tree<C>(ids: &[u32], weight: C) -> Forest<C> {
    Forest {
        edges: edges(ids),
        weight,
    }
}

fn triangle() -> Graph {
    graph(3, &[(0, 1), (1, 2), (2, 0)])
}

fn as_floats(weights: &[i64]) -> Vec<f64> {
    weights
        .iter()
        .map(|&weight| if weight == ABSENT { f64::INFINITY } else { weight as f64 })
        .collect()
}

fn weights_of<C: Copy>(trees: &[Forest<C>]) -> Vec<C> {
    trees.iter().map(|tree| tree.weight).collect()
}

// Known lists.

/// A queue ordered by weight and then by age would list edges 1 and 2 before 0 and 2.
#[test]
fn trees_of_equal_weight_are_listed_by_edge_ids() {
    assert_eq!(
        k_best_spanning_trees(&triangle(), &[1_i64; 3], ALL),
        Ok(vec![tree(&[0, 1], 2), tree(&[0, 2], 2), tree(&[1, 2], 2)])
    );
}

/// Cayley's formula gives 5³ trees.
#[test]
fn asking_for_more_trees_than_exist_lists_each_once() {
    let trees = k_best_spanning_trees(&complete(5).unwrap(), &[0_i64; 10], 126).unwrap();

    assert_eq!(trees.len(), 125);
    assert!(trees.is_sorted_by(|first, second| first.edges < second.edges));
}

#[test]
fn trees_that_differ_only_in_a_parallel_edge_are_listed_apart() {
    // Edge 1 is a bridge, so every tree has it.
    let graph = graph(3, &[(0, 1), (1, 2), (1, 0), (0, 1)]);

    assert_eq!(
        k_best_spanning_trees(&graph, &[4_i64, 7, 2, 4], ALL),
        Ok(vec![tree(&[1, 2], 9), tree(&[0, 1], 11), tree(&[1, 3], 11)])
    );
}

#[test]
fn an_infinite_edge_or_a_self_loop_is_in_no_tree() {
    let with_loop = graph(3, &[(0, 1), (1, 1), (1, 2), (2, 0)]);
    assert_eq!(
        k_best_spanning_trees(&with_loop, &[1, i64::MIN, ABSENT, 2], ALL),
        Ok(vec![tree(&[0, 3], 3)])
    );

    // Without edge 1, node 2 is cut off.
    let path = graph(3, &[(0, 1), (1, 2)]);
    assert_eq!(k_best_spanning_trees(&path, &[1, ABSENT], ALL), Ok(vec![]));
}

#[test]
fn a_graph_of_at_most_one_node_has_one_empty_tree() {
    for nodes in [0, 1] {
        assert_eq!(
            k_best_spanning_trees::<i64>(&graph(nodes, &[]), &[], ALL),
            Ok(vec![tree(&[], 0)])
        );
    }
}

#[test]
fn asking_for_no_trees_still_checks_the_weights() {
    assert_eq!(k_best_spanning_trees(&triangle(), &[1_i64; 3], 0), Ok(vec![]));
    assert_eq!(
        k_best_spanning_trees(&triangle(), &[1_i64; 2], 0),
        Err(ForestError::WeightCount { edges: 3, weights: 2 })
    );
    assert_eq!(
        k_best_spanning_trees(&triangle(), &[1.0, f64::NAN, 1.0], 0),
        Err(ForestError::InvalidWeight { edge: EdgeId::new(1) })
    );
    assert_eq!(
        k_best_spanning_trees(&triangle(), &[1, ABSENT - 1, 1], 0),
        Err(ForestError::Overflow)
    );
}

// The range.

#[test]
fn weights_up_to_the_limit_are_listed_and_heavier_ones_refused() {
    let limit = THREE_NODE_LIMIT;
    assert_eq!(
        k_best_spanning_trees(&triangle(), &[limit, -limit, limit], ALL),
        Ok(vec![tree(&[0, 1], 0), tree(&[1, 2], 0), tree(&[0, 2], 2 * limit)])
    );
    // Edge 2 is refused although the minimum tree avoids it.
    for heavy in [limit + 1, -limit - 1] {
        assert_eq!(
            k_best_spanning_trees(&triangle(), &[0, 0, heavy], 1),
            Err(ForestError::Overflow)
        );
    }
}

#[test]
fn lexicographic_weights_are_ordered_by_every_component() {
    let weights = [[1, 5], [0, 9], [1, -5]].map(Lex::new);
    assert_eq!(
        k_best_spanning_trees(&triangle(), &weights, ALL),
        Ok(vec![
            tree(&[1, 2], Lex::new([1, 4])),
            tree(&[0, 1], Lex::new([1, 14])),
            tree(&[0, 2], Lex::new([2, 0])),
        ])
    );

    let heavy_tail = [[0, 0], [0, 0], [0, THREE_NODE_LIMIT + 1]].map(Lex::new);
    assert_eq!(
        k_best_spanning_trees(&triangle(), &heavy_tail, 1),
        Err(ForestError::Overflow)
    );
}

// Generated graphs.

/// A multigraph of one to six nodes with self-loops, parallel edges and infinite edges,
/// small enough for the oracle. Its weights are often tied, because their spread is
/// sometimes only one or two.
fn weighted_graph(seed: u64) -> (Graph, Vec<i64>) {
    let nodes = 1 + scrambled(seed, 0) % 6;
    let edge_count = (scrambled(seed, 1) % 14) as usize;
    let spread = [1, 2, 4, 20][(scrambled(seed, 2) % 4) as usize];
    let node = |index| (scrambled(seed, index) % nodes) as u32;
    let ends: Vec<(u32, u32)> = (0..edge_count)
        .map(|edge| (node(100 + edge), node(200 + edge)))
        .collect();
    let weights = (0..edge_count)
        .map(|edge| {
            let is_absent = scrambled(seed, 300 + edge).is_multiple_of(10);
            let weight = (scrambled(seed, 400 + edge) % (2 * spread + 1)) as i64 - spread as i64;
            if is_absent { ABSENT } else { weight }
        })
        .collect();
    (graph(nodes as u32, &ends), weights)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_list_is_the_one_the_oracle_finds(seed: u64) {
        let (graph, weights) = weighted_graph(seed);
        for k in [0, 1, 2, 5, ALL] {
            prop_assert_eq!(
                k_best_spanning_trees(&graph, &weights, k).unwrap(),
                brute_force::k_best_spanning_trees(&graph, &weights, k).unwrap(),
                "k = {}", k
            );
        }
    }

    /// The sums here are exact, because the weights are small whole numbers.
    #[test]
    fn whole_float_weights_give_the_integer_list(seed: u64) {
        let (graph, weights) = weighted_graph(seed);
        let floats = k_best_spanning_trees(&graph, &as_floats(&weights), 5).unwrap();
        let integers = k_best_spanning_trees(&graph, &weights, 5).unwrap();
        prop_assert_eq!(as_floats(&weights_of(&integers)), weights_of(&floats));
        for (float, integer) in floats.iter().zip(&integers) {
            prop_assert_eq!(&float.edges, &integer.edges);
        }
    }

    /// Rounding may disturb the order of these weights, but not which trees exist.
    #[test]
    fn every_tree_is_listed_once_despite_rounding(seed: u64) {
        let (graph, weights) = weighted_graph(seed);
        let weights: Vec<f64> = as_floats(&weights).iter().map(|weight| weight / 10.0).collect();
        let sorted_edges = |trees: Vec<Forest<f64>>| {
            let mut edges: Vec<Vec<EdgeId>> = trees.into_iter().map(|tree| tree.edges).collect();
            edges.sort();
            edges
        };
        prop_assert_eq!(
            sorted_edges(k_best_spanning_trees(&graph, &weights, ALL).unwrap()),
            sorted_edges(brute_force::k_best_spanning_trees(&graph, &weights, ALL).unwrap())
        );
    }

    #[test]
    fn permuting_the_edges_keeps_the_weights(seed: u64, salt: u64) {
        let (graph, weights) = weighted_graph(seed);
        let order = shuffled(weights.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&edge| {
                let [first, second] = graph.edges()[edge];
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        let permuted = self::graph(graph.node_count(), &ends);
        let permuted_weights: Vec<i64> = order.iter().map(|&edge| weights[edge]).collect();

        for k in [3, ALL] {
            prop_assert_eq!(
                weights_of(&k_best_spanning_trees(&permuted, &permuted_weights, k).unwrap()),
                weights_of(&k_best_spanning_trees(&graph, &weights, k).unwrap())
            );
        }
    }
}

/// The properties above say little unless the generator reaches disconnected graphs and
/// lists of several trees with ties among them.
#[test]
fn the_generated_graphs_cover_every_kind_of_list() {
    let (mut disconnected, mut several, mut tied) = (0, 0, 0);
    for seed in 0..500 {
        let (graph, weights) = weighted_graph(seed);
        let listed = weights_of(&k_best_spanning_trees(&graph, &weights, ALL).unwrap());
        disconnected += usize::from(listed.is_empty());
        several += usize::from(listed.len() > 5);
        tied += usize::from(listed.windows(2).any(|pair| pair[0] == pair[1]));
    }
    assert!(
        disconnected > 50 && several > 50 && tied > 50,
        "{disconnected} disconnected, {several} with several trees, {tied} tied"
    );
}

/// This graph has too many trees for the oracle, so this checks each entry alone and the
/// order between neighbours.
#[test]
fn a_larger_graph_gets_distinct_spanning_trees_in_order() {
    let graph = gnm(60, 200, 7).unwrap();
    let mut weights = vec![0; 200];
    fill_weights(&mut weights, -5..=5, 8).unwrap();

    let trees = k_best_spanning_trees(&graph, &weights, 200).unwrap();

    assert_eq!(trees.len(), 200);
    assert_eq!(trees[0], minimum_spanning_forest(&graph, &weights).unwrap());
    for tree in &trees {
        let ends: Vec<(u32, u32)> = tree
            .edges
            .iter()
            .map(|&edge| {
                let [first, second] = graph.ends(edge);
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        assert_eq!(ends.len(), 59);
        assert_eq!(components(&self::graph(60, &ends)).count, 1);
        assert_eq!(
            tree.weight,
            tree.edges.iter().map(|edge| weights[edge.index()]).sum::<i64>()
        );
    }
    assert!(trees.is_sorted_by(|first, second| (first.weight, &first.edges) < (second.weight, &second.edges)));
}

// The oracle.

#[test]
fn the_oracle_finds_known_lists() {
    // A triangle with edge 3 parallel to edge 0, an infinite edge 4 and a self-loop.
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0), (1, 0), (0, 2), (1, 1)]);
    let weights = [2_i64, 1, 2, 5, ABSENT, -9];
    let listed = [
        tree(&[0, 1], 3),
        tree(&[1, 2], 3),
        tree(&[0, 2], 4),
        tree(&[1, 3], 6),
        tree(&[2, 3], 7),
    ];

    for k in [0, 1, 4] {
        assert_eq!(
            brute_force::k_best_spanning_trees(&triangle, &weights, k).unwrap(),
            listed[..k]
        );
    }
    assert_eq!(
        brute_force::k_best_spanning_trees(&triangle, &weights, ALL).unwrap(),
        listed
    );
}

#[test]
fn the_oracle_lists_nothing_for_a_disconnected_graph() {
    // Node 2 is isolated, which the oracle's own node numbering leaves out.
    assert_eq!(
        brute_force::k_best_spanning_trees(&graph(3, &[(0, 1)]), &[1_i64], ALL),
        Ok(vec![])
    );
}

#[test]
fn the_oracle_refuses_what_it_cannot_enumerate_or_sum() {
    let parallel = graph(2, &[(0, 1); MAX_EDGES + 1]);
    assert_eq!(
        brute_force::k_best_spanning_trees(&parallel, &[1_i64; MAX_EDGES + 1], 1),
        Err(BruteForceError::TooManyEdges { edges: MAX_EDGES + 1 })
    );
    assert_eq!(
        brute_force::k_best_spanning_trees(&graph(2, &[(0, 1), (0, 1)]), &[ABSENT - 1, 1], 1),
        Err(BruteForceError::Invalid(ForestError::Overflow))
    );
}
