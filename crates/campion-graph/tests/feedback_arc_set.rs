//! The greedy feedback arc set against `topological_order` and its size bound.

use campion_graph::feedback_arc_set::greedy;
use campion_graph::generators::{directed_gnm, random_dag};
use campion_graph::scc::topological_order;
use campion_graph::{Digraph, EdgeId};
use campion_testkit::property_config;
use proptest::prelude::*;

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

/// A digraph of up to `max_nodes` nodes that can have self-loops and parallel edges.
fn small_digraph(max_nodes: u32) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize)
            .prop_map(move |pairs| digraph(nodes, &pairs))
    })
}

/// A generated digraph of up to `max_nodes` nodes, with opposite edges but no self-loops.
fn generated_digraph(max_nodes: u32) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes, any::<u64>()).prop_flat_map(|(nodes, seed)| {
        (0..=nodes * (nodes - 1)).prop_map(move |edges| directed_gnm(nodes, edges, seed).unwrap())
    })
}

fn is_self_loop(graph: &Digraph, edge: EdgeId) -> bool {
    let [source, target] = graph.ends(edge);
    source == target
}

/// Checks that `feedback` is ascending, holds every self-loop, leaves the other edges
/// acyclic, and keeps within the self-loops plus half the other edges.
fn check_feedback(graph: &Digraph, feedback: &[EdgeId]) -> Result<(), TestCaseError> {
    prop_assert!(feedback.windows(2).all(|pair| pair[0] < pair[1]));
    let edges = (0..graph.edge_count()).map(EdgeId::new);
    let (self_loops, others): (Vec<EdgeId>, Vec<EdgeId>) = edges.partition(|&edge| is_self_loop(graph, edge));
    prop_assert!(self_loops.iter().all(|edge| feedback.contains(edge)));

    let kept: Vec<(u32, u32)> = others
        .iter()
        .filter(|edge| !feedback.contains(edge))
        .map(|&edge| {
            let [source, target] = graph.ends(edge);
            (source.index() as u32, target.index() as u32)
        })
        .collect();
    prop_assert!(topological_order(&digraph(graph.node_count(), &kept)).is_ok());
    prop_assert!(feedback.len() <= self_loops.len() + others.len() / 2);
    Ok(())
}

#[test]
fn a_digon_loses_one_edge() {
    let graph = digraph(2, &[(0, 1), (1, 0)]);

    assert_eq!(greedy(&graph).len(), 1);
}

#[test]
fn a_node_with_only_a_self_loop_loses_it() {
    let graph = digraph(2, &[(0, 1), (1, 1)]);

    assert_eq!(greedy(&graph), [EdgeId::new(1)]);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn small_digraphs_lose_a_bounded_feedback_arc_set(graph in small_digraph(12)) {
        check_feedback(&graph, &greedy(&graph))?;
    }

    #[test]
    fn generated_digraphs_lose_a_bounded_feedback_arc_set(graph in generated_digraph(30)) {
        check_feedback(&graph, &greedy(&graph))?;
    }

    #[test]
    fn a_dag_loses_nothing(nodes in 1..=30u32, density in 0.0..=1.0f64, seed: u64) {
        let pairs = nodes * (nodes - 1) / 2;
        let graph = random_dag(nodes, (f64::from(pairs) * density) as u32, seed).unwrap();

        prop_assert_eq!(greedy(&graph), []);
    }
}
