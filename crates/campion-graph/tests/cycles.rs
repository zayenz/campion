//! Johnson's simple cycles against an oracle that tries every set of edges.

use std::convert::Infallible;
use std::ops::ControlFlow;

use campion_graph::cycles::simple_cycles;
use campion_graph::{Digraph, EdgeId, brute_force};
use campion_testkit::property_config;
use proptest::prelude::*;

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

/// A digraph of up to `max_nodes` nodes and `max_edges` edges, with cycles, self-loops
/// and parallel edges.
fn small_digraph(max_nodes: u32, max_edges: usize) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=max_edges).prop_map(move |pairs| digraph(nodes, &pairs))
    })
}

fn all_cycles(graph: &Digraph) -> Vec<Vec<EdgeId>> {
    let mut cycles = Vec::new();
    let ControlFlow::Continue(()) = simple_cycles(graph, |cycle| {
        cycles.push(cycle.to_vec());
        ControlFlow::<Infallible>::Continue(())
    });
    cycles
}

#[test]
fn parallel_edges_and_self_loops_give_cycles_of_their_own() {
    // Two parallel edges 0 → 1, one edge back, and two self-loops on 1.
    let graph = digraph(2, &[(0, 1), (0, 1), (1, 0), (1, 1), (1, 1)]);
    let edges = |ids: &[u32]| ids.iter().copied().map(EdgeId::new).collect::<Vec<_>>();

    assert_eq!(
        all_cycles(&graph),
        [edges(&[0, 2]), edges(&[1, 2]), edges(&[3]), edges(&[4])]
    );
}

#[test]
fn the_callback_stops_the_enumeration() {
    let complete: Vec<(u32, u32)> = (0..5)
        .flat_map(|source| (0..5).map(move |target| (source, target)))
        .collect();
    let graph = digraph(5, &complete);
    let mut calls = 0;

    let outcome = simple_cycles(&graph, |_| {
        calls += 1;
        if calls == 3 {
            ControlFlow::Break("enough")
        } else {
            ControlFlow::Continue(())
        }
    });

    assert_eq!(outcome, ControlFlow::Break("enough"));
    assert_eq!(calls, 3);
}

#[test]
fn a_long_cycle_does_not_overflow_the_stack() {
    let ring: Vec<(u32, u32)> = (0..200_000).map(|node| (node, (node + 1) % 200_000)).collect();

    let cycles = all_cycles(&digraph(200_000, &ring));

    assert_eq!(cycles.len(), 1);
    assert_eq!(cycles[0].len(), 200_000);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_cycles_agree_with_the_oracle_once_each(graph in small_digraph(5, 12)) {
        let mut found = all_cycles(&graph);
        let mut expected = brute_force::simple_cycles(&graph).unwrap();
        found.sort();
        expected.sort();

        prop_assert_eq!(found, expected);
    }
}
