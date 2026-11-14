//! Yen's k shortest simple paths against the enumerating oracle on graphs and digraphs,
//! each path checked from the input, and the refusals.

use std::collections::BTreeSet;

use campion_graph::generators::{directed_gnm, fill_weights, gnm};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_path_search::brute_force;
use campion_path_search::dijkstra::NegativeWeight;
use campion_path_search::single_source::Instance;
use campion_path_search::yen::{SimplePath, YenError, shortest_simple_paths};
use campion_testkit::property_config;
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// An edge of a test graph: its source, its target and its weight.
type Edge = (u32, u32, i64);

fn digraph(nodes: u32, edges: &[Edge]) -> (Digraph, Vec<i64>) {
    let (sources, targets): (Vec<u32>, Vec<u32>) = edges.iter().map(|edge| (edge.0, edge.1)).unzip();
    let weights = edges.iter().map(|edge| edge.2).collect();
    (Digraph::from_edges(nodes, &sources, &targets).unwrap(), weights)
}

/// Weights from 0 to 3, so that paths of equal length are common.
fn tying_weights(edges: u32, seed: u64) -> Vec<i64> {
    let mut weights = vec![0; edges as usize];
    fill_weights(&mut weights, 0..=3, seed).unwrap();
    weights
}

/// Confirms from the input alone that every path runs from `source` to `target` along
/// edges that each leave the node where the one before it ends, in their direction only
/// when `is_directed`, visits no node twice, has its reported length, and that no path
/// repeats.
fn assert_simple_paths(
    edges: &[[NodeId; 2]],
    is_directed: bool,
    weights: &[i64],
    [source, target]: [NodeId; 2],
    paths: &[SimplePath],
) {
    let mut distinct = BTreeSet::new();
    for path in paths {
        assert!(distinct.insert(path.edges.clone()), "{path:?} repeats");
        let mut visited = BTreeSet::from([source]);
        let mut node = source;
        let mut length = 0;
        for edge in &path.edges {
            node = match edges[edge.index()] {
                [from, to] if from == node => to,
                [from, to] if to == node && !is_directed => from,
                _ => panic!("{edge:?} of {path:?} does not leave {node:?}"),
            };
            assert!(visited.insert(node), "{path:?} visits {node:?} twice");
            assert_ne!(weights[edge.index()], INFINITE, "{path:?} takes an absent edge");
            length += weights[edge.index()];
        }
        assert_eq!(node, target, "{path:?} does not end at the target");
        assert_eq!(length, path.length, "{path:?} has another length");
    }
}

/// Finds `count` paths between every pair of nodes, checks each from the input, and
/// compares them with the oracle.
fn assert_agrees_with_oracle<'a>(
    instance_from: impl Fn(NodeId) -> Instance<'a, i64>,
    edges: &[[NodeId; 2]],
    is_directed: bool,
    weights: &[i64],
    nodes: u32,
    count: usize,
) {
    for source in (0..nodes).map(NodeId::new) {
        let instance = instance_from(source);
        for target in (0..nodes).map(NodeId::new) {
            let paths = shortest_simple_paths(&instance, target, count).unwrap();
            assert_simple_paths(edges, is_directed, weights, [source, target], &paths);
            let oracle = brute_force::shortest_simple_paths(&instance, target, count).unwrap();
            assert_eq!(paths, oracle, "from {source:?} to {target:?}");
        }
    }
}

#[test]
fn generated_digraphs_agree_with_the_oracle() {
    for seed in 0..6 {
        let graph = directed_gnm(7, 18, seed).unwrap();
        let weights = tying_weights(18, seed);
        for count in [1, 4, 1000] {
            assert_agrees_with_oracle(
                |source| Instance::directed(&graph, &weights, source).unwrap(),
                graph.edges(),
                true,
                &weights,
                7,
                count,
            );
        }
    }
}

#[test]
fn generated_graphs_agree_with_the_oracle() {
    for seed in 0..6 {
        let graph = gnm(7, 11, seed).unwrap();
        let weights = tying_weights(11, seed);
        for count in [1, 4, 1000] {
            assert_agrees_with_oracle(
                |source| Instance::undirected(&graph, &weights, source).unwrap(),
                graph.edges(),
                false,
                &weights,
                7,
                count,
            );
        }
    }
}

#[test]
fn paths_come_by_length_then_edge_count_then_edge_ids() {
    // Edge 0 then 1 and edge 2 alone both have length 2; edges 3 then 4 tie with edges 0
    // then 1 on length and edge count.
    let (graph, weights) = digraph(4, &[(0, 1, 1), (1, 3, 1), (0, 3, 2), (0, 2, 1), (2, 3, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = shortest_simple_paths(&instance, NodeId::new(3), 5).unwrap();

    let edges: Vec<Vec<EdgeId>> = paths.into_iter().map(|path| path.edges).collect();
    let ids = |ids: &[u32]| ids.iter().copied().map(EdgeId::new).collect::<Vec<_>>();
    assert_eq!(edges, [ids(&[2]), ids(&[0, 1]), ids(&[3, 4])]);
}

#[test]
fn a_cycle_of_zero_weight_does_not_trap_the_spur_search() {
    // Edge 0 and edge 1 close a cycle of zero weight, and edge 0 is the lowest edge on a
    // shortest way from node 0.
    let (graph, weights) = digraph(3, &[(0, 1, 0), (1, 0, 0), (0, 2, 5), (1, 2, 5)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = shortest_simple_paths(&instance, NodeId::new(2), 3).unwrap();

    assert_simple_paths(graph.edges(), true, &weights, [NodeId::new(0), NodeId::new(2)], &paths);
    assert_eq!(
        paths,
        brute_force::shortest_simple_paths(&instance, NodeId::new(2), 3).unwrap()
    );
    assert_eq!(paths[0].edges, [EdgeId::new(2)]);
}

#[test]
fn fewer_simple_paths_than_asked_gives_them_all() {
    let (graph, weights) = digraph(3, &[(0, 1, 1), (1, 2, 1), (0, 2, 3), (2, 0, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = shortest_simple_paths(&instance, NodeId::new(2), 10).unwrap();

    let lengths: Vec<i64> = paths.iter().map(|path| path.length).collect();
    assert_eq!(lengths, [2, 3]);
}

#[test]
fn an_unreachable_target_gives_no_path() {
    // The only edge into node 2 has an infinite weight, so it is absent.
    let (graph, weights) = digraph(3, &[(0, 1, 1), (1, 2, INFINITE), (2, 0, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    assert_eq!(shortest_simple_paths(&instance, NodeId::new(2), 3).unwrap(), []);
}

#[test]
fn the_source_as_target_gives_the_one_path_without_edges() {
    let (graph, weights) = digraph(2, &[(0, 1, 1), (1, 0, 1)]);
    let instance = Instance::directed(&graph, &weights, NodeId::new(0)).unwrap();

    let paths = shortest_simple_paths(&instance, NodeId::new(0), 3).unwrap();

    assert_eq!(
        paths,
        [SimplePath {
            length: 0,
            edges: Vec::new()
        }]
    );
    assert_eq!(shortest_simple_paths(&instance, NodeId::new(1), 0).unwrap(), []);
}

#[test]
fn a_negative_weight_and_an_unknown_target_are_refused() {
    let graph = Graph::from_edges(2, &[0, 0], &[1, 1]).unwrap();
    let negative = Instance::undirected(&graph, &[1, -1], NodeId::new(0)).unwrap();
    let valid = Instance::undirected(&graph, &[1, 1], NodeId::new(0)).unwrap();

    assert_eq!(
        shortest_simple_paths(&negative, NodeId::new(5), 1),
        Err(YenError::NegativeWeight(NegativeWeight { edge: EdgeId::new(1) }))
    );
    assert_eq!(
        shortest_simple_paths(&valid, NodeId::new(5), 1),
        Err(YenError::UnknownTarget {
            target: NodeId::new(5),
            nodes: 2
        })
    );
}

/// A case of the property tests: edges that can be self-loops, parallel, zero and
/// infinite, and an order of them.
#[derive(Debug, Clone)]
struct Case {
    nodes: u32,
    edges: Vec<Edge>,
    order: Vec<usize>,
}

/// A weight that is often zero and ties often, and one time in eight infinite.
fn small_weight() -> impl Strategy<Value = i64> {
    prop_oneof![7 => 0_i64..=3, 1 => Just(INFINITE)]
}

fn any_case() -> impl Strategy<Value = Case> {
    (1..=6_u32).prop_flat_map(|nodes| {
        let edge = (0..nodes, 0..nodes, small_weight());
        prop::collection::vec(edge, 0..=14).prop_flat_map(move |edges| {
            let order = Just((0..edges.len()).collect::<Vec<_>>()).prop_shuffle();
            (Just(edges), order).prop_map(move |(edges, order)| Case { nodes, edges, order })
        })
    })
}

/// Returns the lengths of up to `count` paths between every pair of nodes, in row-major
/// order.
fn every_length(graph: &Digraph, weights: &[i64], count: usize) -> Vec<Vec<i64>> {
    let nodes = graph.node_count();
    let mut lengths = Vec::new();
    for source in (0..nodes).map(NodeId::new) {
        let instance = Instance::directed(graph, weights, source).unwrap();
        for target in (0..nodes).map(NodeId::new) {
            let paths = shortest_simple_paths(&instance, target, count).unwrap();
            lengths.push(paths.iter().map(|path| path.length).collect());
        }
    }
    lengths
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn any_small_digraph_agrees_with_the_oracle(case in any_case(), count in 0_usize..8) {
        let (graph, weights) = digraph(case.nodes, &case.edges);
        assert_agrees_with_oracle(
            |source| Instance::directed(&graph, &weights, source).unwrap(),
            graph.edges(),
            true,
            &weights,
            case.nodes,
            count,
        );
    }

    #[test]
    fn permuting_the_edges_leaves_the_lengths_unchanged(case in any_case(), count in 1_usize..8) {
        let (graph, weights) = digraph(case.nodes, &case.edges);
        let permuted: Vec<Edge> = case.order.iter().map(|&position| case.edges[position]).collect();
        let (permuted_graph, permuted_weights) = digraph(case.nodes, &permuted);

        prop_assert_eq!(
            every_length(&graph, &weights, count),
            every_length(&permuted_graph, &permuted_weights, count)
        );
    }
}
