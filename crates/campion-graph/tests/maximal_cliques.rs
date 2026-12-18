//! Maximal clique enumeration against the subset oracle and the definition, on
//! multigraphs, with early stops and under permuted input edges.

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use campion_graph::{Graph, NodeId, SimpleGraph, brute_force, maximal_cliques};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely.
fn multigraph_pairs(max_nodes: u32, max_edges_per_node: usize) -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=max_edges_per_node * nodes as usize);
        (Just(nodes), pairs)
    })
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Returns every clique that [`maximal_cliques::enumerate`] reports, in the order it
/// reports them.
fn reported_cliques(graph: &Graph) -> Vec<Vec<NodeId>> {
    let mut cliques = Vec::new();
    let flow = maximal_cliques::enumerate(graph, |clique| {
        cliques.push(clique.to_vec());
        ControlFlow::Continue(())
    });
    assert_eq!(flow, ControlFlow::Continue(()));
    cliques
}

fn ids(nodes: &[u32]) -> Vec<NodeId> {
    nodes.iter().copied().map(NodeId::new).collect()
}

/// Checks the definition: each clique is in ascending order, its nodes are all adjacent,
/// no other node is adjacent to all of them, and none is reported twice.
fn check_cliques(graph: &Graph, cliques: &[Vec<NodeId>]) -> Result<(), TestCaseError> {
    let simple = SimpleGraph::new(graph);
    let is_adjacent = |first: NodeId, second: NodeId| simple.neighbours(first).contains(&second);
    for clique in cliques {
        prop_assert!(!clique.is_empty());
        prop_assert!(
            clique.windows(2).all(|pair| pair[0] < pair[1]),
            "{:?} is not ascending",
            clique
        );
        for (index, &first) in clique.iter().enumerate() {
            prop_assert!(clique[index + 1..].iter().all(|&second| is_adjacent(first, second)));
        }
        let extends = |node: NodeId| !clique.contains(&node) && clique.iter().all(|&member| is_adjacent(node, member));
        prop_assert!(
            !(0..graph.node_count()).map(NodeId::new).any(extends),
            "{:?} is not maximal",
            clique
        );
    }
    let distinct: BTreeSet<&Vec<NodeId>> = cliques.iter().collect();
    prop_assert_eq!(distinct.len(), cliques.len());
    Ok(())
}

#[test]
fn loops_parallel_edges_and_isolated_nodes() {
    // A triangle 0, 1, 2 with a parallel edge and a loop, a pendant node 3 on node 0 and
    // an isolated node 4.
    let graph = graph(5, &[(0, 1), (1, 0), (1, 2), (2, 2), (2, 0), (0, 3)]);

    let mut cliques = reported_cliques(&graph);
    cliques.sort();

    assert_eq!(cliques, [ids(&[0, 1, 2]), ids(&[0, 3]), ids(&[4])]);
}

#[test]
fn a_graph_without_nodes_has_no_maximal_clique() {
    assert_eq!(reported_cliques(&graph(0, &[])), Vec::<Vec<NodeId>>::new());
}

#[test]
fn a_complete_graph_is_one_clique() {
    let pairs: Vec<(u32, u32)> = (0..6)
        .flat_map(|first| (first + 1..6).map(move |second| (first, second)))
        .collect();

    assert_eq!(reported_cliques(&graph(6, &pairs)), [ids(&[0, 1, 2, 3, 4, 5])]);
}

/// Returns the Moon-Moser graph on `nodes` nodes, the complement of a perfect matching of
/// 2k and 2k + 1. It has 2^(nodes / 2) maximal cliques, each choosing one node of every
/// matched pair.
fn moon_moser(nodes: u32) -> Graph {
    let pairs: Vec<(u32, u32)> = (0..nodes)
        .flat_map(|first| (first + 1..nodes).map(move |second| (first, second)))
        .filter(|&(first, second)| first / 2 != second / 2)
        .collect();
    graph(nodes, &pairs)
}

#[test]
fn a_moon_moser_graph_has_every_choice_of_one_node_per_pair() {
    let graph = moon_moser(12);

    let cliques = reported_cliques(&graph);

    assert_eq!(cliques.len(), 1 << 6);
    check_cliques(&graph, &cliques).unwrap();
}

#[test]
fn a_stop_ends_the_enumeration_at_once() {
    let graph = moon_moser(12);

    for stop_at in [1, 2, 17] {
        let mut visits = 0;
        let flow = maximal_cliques::enumerate(&graph, |_| {
            visits += 1;
            if visits == stop_at {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });

        assert_eq!(flow, ControlFlow::Break(()));
        assert_eq!(visits, stop_at);
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_cliques_match_the_oracle((nodes, pairs) in multigraph_pairs(12, 4)) {
        let graph = graph(nodes, &pairs);

        let mut cliques = reported_cliques(&graph);
        check_cliques(&graph, &cliques)?;
        cliques.sort();

        prop_assert_eq!(cliques, brute_force::maximal_cliques(&graph).unwrap());
    }

    /// Graphs beyond the oracle's reach, dense enough for large cliques.
    #[test]
    fn larger_graphs_report_each_maximal_clique_once((nodes, pairs) in multigraph_pairs(60, 12)) {
        let graph = graph(nodes, &pairs);

        check_cliques(&graph, &reported_cliques(&graph))?;
    }

    #[test]
    fn permuting_the_input_edges_keeps_the_cliques((nodes, pairs) in multigraph_pairs(30, 8), salt: u64) {
        let permuted: Vec<(u32, u32)> = shuffled(pairs.len(), salt).into_iter().map(|index| pairs[index]).collect();

        let before: BTreeSet<Vec<NodeId>> = reported_cliques(&graph(nodes, &pairs)).into_iter().collect();
        let after: BTreeSet<Vec<NodeId>> = reported_cliques(&graph(nodes, &permuted)).into_iter().collect();

        prop_assert_eq!(before, after);
    }
}
