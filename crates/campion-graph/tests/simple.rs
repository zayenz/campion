//! The simple-graph views against a brute-force construction on multigraphs.

use std::collections::BTreeMap;

use campion_graph::{Digraph, EdgeId, Graph, NodeId, SimpleDigraph, SimpleGraph, brute_force};
use campion_testkit::property_config;
use proptest::prelude::*;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely.
fn multigraph_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize);
        (Just(nodes), pairs)
    })
}

fn ends(pairs: &[(u32, u32)]) -> (Vec<u32>, Vec<u32>) {
    pairs.iter().copied().unzip()
}

/// Lists each node's entries as (neighbour, edges), in the order the view gives them.
fn entries<'a>(
    node_count: u32,
    neighbours: impl Fn(NodeId) -> &'a [NodeId],
    parallel_edges: impl Fn(NodeId, usize) -> &'a [EdgeId],
) -> Vec<Vec<(NodeId, Vec<EdgeId>)>> {
    let node_entries = |node| {
        let entry = |(index, &neighbour)| (neighbour, parallel_edges(node, index).to_vec());
        neighbours(node).iter().enumerate().map(entry).collect()
    };
    (0..node_count).map(NodeId::new).map(node_entries).collect()
}

/// Lists the oracle's maps in ascending order of neighbour.
fn sorted_entries(adjacency: Vec<BTreeMap<NodeId, Vec<EdgeId>>>) -> Vec<Vec<(NodeId, Vec<EdgeId>)>> {
    adjacency.into_iter().map(|map| map.into_iter().collect()).collect()
}

#[test]
fn a_loop_vanishes_and_parallel_edges_share_an_entry() {
    let graph = Graph::from_edges(3, &[2, 0, 1, 2], &[0, 2, 1, 2]).unwrap();
    let simple = SimpleGraph::new(&graph);

    assert_eq!(simple.neighbours(NodeId::new(0)), [NodeId::new(2)]);
    assert_eq!(
        simple.parallel_edges(NodeId::new(2), 0),
        [EdgeId::new(0), EdgeId::new(1)]
    );
    assert_eq!(simple.degree(NodeId::new(1)), 0);
    assert_eq!(simple.edge_count(), 1);
}

#[test]
fn opposite_arcs_give_an_entry_in_each_direction() {
    let graph = Digraph::from_edges(2, &[0, 1, 0, 1], &[1, 0, 1, 1]).unwrap();
    let simple = SimpleDigraph::new(&graph);

    assert_eq!(
        simple.out_parallel_edges(NodeId::new(0), 0),
        [EdgeId::new(0), EdgeId::new(2)]
    );
    assert_eq!(simple.in_parallel_edges(NodeId::new(0), 0), [EdgeId::new(1)]);
    assert_eq!(simple.out_neighbours(NodeId::new(1)), [NodeId::new(0)]);
    assert_eq!(simple.edge_count(), 2);
}

#[test]
fn a_graph_without_nodes_has_an_empty_view() {
    let simple = SimpleGraph::new(&Graph::from_edges(0, &[], &[]).unwrap());

    assert_eq!((simple.node_count(), simple.edge_count()), (0, 0));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_graph_view_matches_brute_force((nodes, pairs) in multigraph_pairs(10)) {
        let (sources, targets) = ends(&pairs);
        let graph = Graph::from_edges(nodes, &sources, &targets).unwrap();
        let simple = SimpleGraph::new(&graph);
        let expected = sorted_entries(brute_force::simple_adjacency(&graph));

        prop_assert_eq!(entries(nodes, |node| simple.neighbours(node), |node, index| simple.parallel_edges(node, index)), expected.clone());
        let pair_count: usize = expected.iter().map(Vec::len).sum();
        prop_assert_eq!(2 * simple.edge_count() as usize, pair_count);
    }

    #[test]
    fn the_digraph_view_matches_brute_force((nodes, pairs) in multigraph_pairs(10)) {
        let (sources, targets) = ends(&pairs);
        let graph = Digraph::from_edges(nodes, &sources, &targets).unwrap();
        let simple = SimpleDigraph::new(&graph);
        let outgoing = sorted_entries(brute_force::simple_out_adjacency(&graph));
        let incoming = sorted_entries(brute_force::simple_in_adjacency(&graph));

        prop_assert_eq!(
            entries(nodes, |node| simple.out_neighbours(node), |node, index| simple.out_parallel_edges(node, index)),
            outgoing.clone()
        );
        prop_assert_eq!(
            entries(nodes, |node| simple.in_neighbours(node), |node, index| simple.in_parallel_edges(node, index)),
            incoming
        );
        prop_assert_eq!(simple.edge_count() as usize, outgoing.iter().map(Vec::len).sum::<usize>());
    }

    /// Forgetting directions gives the view of the graph with the same edges.
    #[test]
    fn the_underlying_view_of_a_digraph_is_that_of_its_graph((nodes, pairs) in multigraph_pairs(10)) {
        let (sources, targets) = ends(&pairs);
        let digraph = Digraph::from_edges(nodes, &sources, &targets).unwrap();
        let graph = Graph::from_edges(nodes, &sources, &targets).unwrap();

        prop_assert_eq!(SimpleGraph::underlying(&digraph), SimpleGraph::new(&graph));
    }
}
