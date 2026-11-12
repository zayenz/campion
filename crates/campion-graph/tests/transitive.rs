//! Transitive closure and reduction against a reachability oracle.

use campion_graph::transitive::{Closure, closure, reduction};
use campion_graph::{Digraph, EdgeId, NodeId, directed_bfs};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

fn edge_ids(edges: &[u32]) -> Vec<EdgeId> {
    edges.iter().copied().map(EdgeId::new).collect()
}

/// A digraph of up to `max_nodes` nodes that can have cycles, self-loops and parallel edges.
fn small_digraph(max_nodes: u32) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize)
            .prop_map(move |pairs| digraph(nodes, &pairs))
    })
}

/// A digraph of up to `max_nodes` nodes whose edges run up the ids, with parallel edges.
fn small_dag(max_nodes: u32) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize).prop_map(move |pairs| {
            let ascending: Vec<(u32, u32)> = pairs
                .into_iter()
                .filter(|(a, b)| a != b)
                .map(|(a, b)| (a.min(b), a.max(b)))
                .collect();
            digraph(nodes, &ascending)
        })
    })
}

fn nodes(graph: &Digraph) -> impl Iterator<Item = NodeId> + 'static {
    (0..graph.node_count()).map(NodeId::new)
}

/// Per node, which nodes a breadth-first search from it reaches.
fn reachability(graph: &Digraph) -> Vec<Vec<bool>> {
    nodes(graph)
        .map(|source| directed_bfs(graph, source).levels.iter().map(Option::is_some).collect())
        .collect()
}

fn table(graph: &Digraph, reach: &Closure) -> Vec<Vec<bool>> {
    nodes(graph)
        .map(|from| nodes(graph).map(|to| reach.reaches(from, to)).collect())
        .collect()
}

/// The subgraph of `graph` with only `edges`.
fn restricted(graph: &Digraph, edges: &[EdgeId]) -> Digraph {
    let pairs: Vec<(u32, u32)> = edges
        .iter()
        .map(|&edge| {
            let [source, target] = graph.ends(edge);
            (source.index() as u32, target.index() as u32)
        })
        .collect();
    digraph(graph.node_count(), &pairs)
}

#[test]
fn a_bidirected_path_keeps_both_directions_without_a_spanning_cycle() {
    // a ↔ b ↔ c, with a parallel b → c.
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 1), (1, 2)]);

    assert_eq!(reduction(&graph), edge_ids(&[0, 1, 2, 3]));
}

#[test]
fn self_loops_and_parallel_edges_are_dropped() {
    let graph = digraph(2, &[(0, 0), (0, 1), (0, 1), (1, 1)]);
    let reach = closure(&graph);

    assert_eq!(reduction(&graph), edge_ids(&[1]));
    assert!(reach.reaches(NodeId::new(1), NodeId::new(1)));
    assert!(!reach.reaches(NodeId::new(1), NodeId::new(0)));
}

#[test]
fn rows_wider_than_a_word_join_correctly() {
    let chain: Vec<(u32, u32)> = (0..149).map(|node| (node, node + 1)).collect();
    let graph = digraph(150, &chain);
    let reach = closure(&graph);

    assert!(reach.reaches(NodeId::new(0), NodeId::new(149)));
    assert!(!reach.reaches(NodeId::new(149), NodeId::new(0)));
    assert_eq!(reduction(&graph).len(), 149);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_closure_agrees_with_the_reachability_oracle(graph in small_digraph(12)) {
        prop_assert_eq!(table(&graph, &closure(&graph)), reachability(&graph));
    }

    #[test]
    fn the_closure_of_a_dag_agrees_with_the_reachability_oracle(graph in small_dag(12)) {
        prop_assert_eq!(table(&graph, &closure(&graph)), reachability(&graph));
    }

    #[test]
    fn the_reduction_keeps_the_closure_with_input_edges(graph in small_digraph(12)) {
        let edges = reduction(&graph);

        prop_assert!(edges.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(edges.iter().all(|edge| edge.index() < graph.edge_count() as usize));
        prop_assert_eq!(reachability(&restricted(&graph, &edges)), reachability(&graph));
    }

    #[test]
    fn the_reduction_of_a_dag_is_minimal(graph in small_dag(12)) {
        let edges = reduction(&graph);
        let reach = reachability(&graph);

        prop_assert_eq!(&reachability(&restricted(&graph, &edges)), &reach);
        for position in 0..edges.len() {
            let mut fewer = edges.clone();
            fewer.remove(position);
            prop_assert_ne!(&reachability(&restricted(&graph, &fewer)), &reach);
        }
    }

    #[test]
    fn permuting_the_edges_leaves_the_closure_unchanged(graph in small_digraph(12), salt: u64) {
        let pairs: Vec<(u32, u32)> = shuffled(graph.edges().len(), salt)
            .into_iter()
            .map(|position| {
                let [source, target] = graph.edges()[position];
                (source.index() as u32, target.index() as u32)
            })
            .collect();
        let permuted = digraph(graph.node_count(), &pairs);

        prop_assert_eq!(table(&permuted, &closure(&permuted)), table(&graph, &closure(&graph)));
    }
}
