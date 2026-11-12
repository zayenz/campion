//! Bitset graphs against the adjacency of the graphs they come from.

use std::collections::BTreeSet;

use campion_graph::{BitGraph, Graph, NodeId};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

/// A graph of up to `max_nodes` nodes with self-loops and parallel edges.
fn multigraph(max_nodes: u32) -> impl Strategy<Value = Graph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=4 * nodes as usize).prop_map(move |pairs| {
            let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.into_iter().unzip();
            Graph::from_edges(nodes, &sources, &targets).unwrap()
        })
    })
}

fn nodes(count: u32) -> impl Iterator<Item = NodeId> + Clone {
    (0..count).map(NodeId::new)
}

/// The pairs of different nodes joined by at least one edge, lower node first.
fn simple_pairs(graph: &Graph) -> BTreeSet<(NodeId, NodeId)> {
    graph
        .edges()
        .iter()
        .filter(|[a, b]| a != b)
        .map(|&[a, b]| (a.min(b), a.max(b)))
        .collect()
}

fn adjacent_pairs(bits: &BitGraph) -> BTreeSet<(NodeId, NodeId)> {
    let all = nodes(bits.node_count());
    all.clone()
        .flat_map(|a| all.clone().map(move |b| (a, b)))
        .filter(|&(a, b)| bits.is_adjacent(a, b))
        .inspect(|&(a, b)| assert!(bits.is_adjacent(b, a), "adjacency is symmetric"))
        .filter(|(a, b)| a < b)
        .collect()
}

/// The set of `members` as a row of `bits`.
fn node_set(bits: &BitGraph, members: impl IntoIterator<Item = NodeId>) -> Vec<u64> {
    let mut set = vec![0; bits.words_per_row()];
    for node in members {
        set[node.index() / 64] |= 1 << (node.index() % 64);
    }
    set
}

#[test]
fn rows_cross_word_boundaries() {
    let graph = Graph::from_edges(130, &[0, 63, 64], &[129, 64, 129]).unwrap();
    let bits = BitGraph::from(&graph);

    assert_eq!(bits.words_per_row(), 3);
    assert_eq!(
        bits.neighbourhood(NodeId::new(129)),
        node_set(&bits, nodes(130).filter(|n| [0, 64].contains(&n.index())))
    );
    assert_eq!(bits.complement().degree(NodeId::new(129)), 127);
}

#[test]
#[should_panic(expected = "repeats")]
fn an_induced_subgraph_rejects_a_repeated_node() {
    let bits = BitGraph::from(&Graph::from_edges(2, &[0], &[1]).unwrap());
    bits.induced(&[NodeId::new(1), NodeId::new(1)]);
}

#[test]
#[should_panic(expected = "one word per 64 nodes")]
fn a_set_of_the_wrong_width_panics() {
    let bits = BitGraph::from(&Graph::from_edges(2, &[0], &[1]).unwrap());
    bits.degree_in(NodeId::new(0), &[0, 0]);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn adjacency_is_the_simple_view_of_the_graph(graph in multigraph(140)) {
        let bits = BitGraph::from(&graph);
        let pairs = simple_pairs(&graph);

        prop_assert_eq!(adjacent_pairs(&bits), pairs.clone());
        for node in nodes(graph.node_count()) {
            let neighbours: BTreeSet<NodeId> =
                pairs.iter().filter_map(|&(a, b)| if a == node { Some(b) } else if b == node { Some(a) } else { None }).collect();
            prop_assert_eq!(bits.degree(node) as usize, neighbours.len());
            prop_assert_eq!(bits.neighbourhood(node), node_set(&bits, neighbours.iter().copied()));
        }
    }

    #[test]
    fn neighbourhood_queries_intersect_with_a_set(graph in multigraph(140), salt: u64) {
        let bits = BitGraph::from(&graph);
        let members: Vec<NodeId> = nodes(graph.node_count()).filter(|node| !scrambled(salt, node.index()).is_multiple_of(3)).collect();

        for node in nodes(graph.node_count()) {
            let common: Vec<NodeId> = members.iter().copied().filter(|&other| bits.is_adjacent(node, other)).collect();
            let mut set = node_set(&bits, members.iter().copied());
            bits.retain_neighbours(node, &mut set);

            prop_assert_eq!(bits.degree_in(node, &node_set(&bits, members.iter().copied())) as usize, common.len());
            prop_assert_eq!(set, node_set(&bits, common));
        }
    }

    #[test]
    fn an_induced_subgraph_is_the_restriction_with_ids_mapped_back(graph in multigraph(80), salt: u64, keep in 0.0..=1.0) {
        let bits = BitGraph::from(&graph);
        let count = graph.node_count() as usize;
        let chosen: Vec<NodeId> = shuffled(count, salt)
            .into_iter()
            .take((count as f64 * keep) as usize)
            .map(|index| NodeId::new(index as u32))
            .collect();

        let induced = bits.induced(&chosen);

        prop_assert_eq!(&induced.originals, &chosen);
        prop_assert_eq!(induced.graph.node_count() as usize, chosen.len());
        for a in nodes(induced.graph.node_count()) {
            for b in nodes(induced.graph.node_count()) {
                let (original_a, original_b) = (induced.originals[a.index()], induced.originals[b.index()]);
                prop_assert_eq!(induced.graph.is_adjacent(a, b), bits.is_adjacent(original_a, original_b));
            }
        }
    }

    #[test]
    fn the_complement_holds_exactly_the_missing_non_loop_pairs(graph in multigraph(140)) {
        let bits = BitGraph::from(&graph);
        let complement = bits.complement();

        for a in nodes(graph.node_count()) {
            for b in nodes(graph.node_count()) {
                prop_assert_eq!(complement.is_adjacent(a, b), a != b && !bits.is_adjacent(a, b));
            }
        }
        prop_assert_eq!(complement.complement(), bits);
    }
}
