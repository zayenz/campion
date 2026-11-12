//! Vertex cover approximations against an exhaustive optimum.

use campion_graph::vertex_cover::{VertexCoverError, local_ratio_cover, matching_cover};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::property_config;
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &firsts, &seconds).unwrap()
}

/// A graph of up to `max_nodes` nodes, with self-loops and parallel edges.
fn small_graph(max_nodes: u32) -> impl Strategy<Value = Graph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

/// A small graph with one weight per node.
fn small_weighted_graph(max_nodes: u32) -> impl Strategy<Value = (Graph, Vec<i64>)> {
    small_graph(max_nodes).prop_flat_map(|graph| {
        let weights = prop::collection::vec(0..=20_i64, graph.node_count() as usize);
        (Just(graph), weights)
    })
}

/// Returns whether `nodes` holds an end of every edge that is not a self-loop.
fn is_cover(graph: &Graph, nodes: &[NodeId]) -> bool {
    graph
        .edges()
        .iter()
        .all(|[first, second]| first == second || nodes.contains(first) || nodes.contains(second))
}

/// The least weight of a cover, by trying every set of nodes.
fn optimum(graph: &Graph, weights: &[i64]) -> i64 {
    let node_count = graph.node_count();
    (0_u32..1 << node_count)
        .filter_map(|set| {
            let nodes: Vec<NodeId> = (0..node_count)
                .filter(|node| set & 1 << node != 0)
                .map(NodeId::new)
                .collect();
            is_cover(graph, &nodes).then(|| nodes.iter().map(|node| weights[node.index()]).sum())
        })
        .min()
        .expect("every node together is a cover")
}

#[test]
fn a_negative_weight_is_named() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        local_ratio_cover(&path, &[1, -1, 1]),
        Err(VertexCoverError::NegativeWeight { node: NodeId::new(1) })
    );
}

#[test]
fn weights_whose_sum_could_overflow_are_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        local_ratio_cover(&path, &[i64::MAX / 2, 1, i64::MAX / 2]),
        Err(VertexCoverError::Overflow)
    );
    assert_eq!(
        local_ratio_cover(&path, &[i64::MAX, 0, 0]),
        Err(VertexCoverError::Overflow)
    );
    assert!(local_ratio_cover(&path, &[i64::MAX / 2, 0, i64::MAX / 2]).is_ok());
}

#[test]
fn a_weight_per_node_is_required() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        local_ratio_cover(&path, &[1, 1]),
        Err(VertexCoverError::WeightCount {
            expected: 3,
            weights: 2
        })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_matching_cover_is_within_twice_the_smallest(graph in small_graph(10)) {
        let cover = matching_cover(&graph);

        prop_assert!(is_cover(&graph, &cover.nodes));
        prop_assert!(cover.nodes.len() as i64 <= 2 * optimum(&graph, &vec![1; graph.node_count() as usize]));
        prop_assert_eq!(cover.nodes.len(), 2 * cover.matching.len());
        let matched_ends: Vec<NodeId> = cover.matching.iter().flat_map(|&edge| graph.ends(edge)).collect();
        prop_assert!(cover.nodes.iter().all(|node| matched_ends.contains(node)));
    }

    #[test]
    fn the_local_ratio_cover_is_within_twice_the_lightest((graph, weights) in small_weighted_graph(10)) {
        let cover = local_ratio_cover(&graph, &weights).unwrap();
        let lightest = optimum(&graph, &weights);

        prop_assert!(is_cover(&graph, &cover.nodes));
        prop_assert_eq!(cover.weight, cover.nodes.iter().map(|node| weights[node.index()]).sum::<i64>());
        prop_assert!(cover.weight <= 2 * lightest);

        // The packing is feasible, so its total bounds the optimum from below.
        let mut paid = vec![0; weights.len()];
        for (index, &payment) in cover.packing.iter().enumerate() {
            prop_assert!(payment >= 0);
            for end in graph.ends(EdgeId::new(index as u32)) {
                paid[end.index()] += payment;
            }
        }
        prop_assert!(paid.iter().zip(&weights).all(|(paid, weight)| paid <= weight));
        let packed: i64 = cover.packing.iter().sum();
        prop_assert!(packed <= lightest);
        prop_assert!(cover.weight <= 2 * packed);
    }
}
