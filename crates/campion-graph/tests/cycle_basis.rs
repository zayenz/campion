//! The public behaviour of the fundamental cycle basis.

use std::collections::BTreeSet;

use campion_graph::{EdgeId, Graph, NodeId, components, fundamental_cycles};
use campion_testkit::property_config;
use proptest::prelude::*;

#[test]
fn a_forest_has_no_cycles() {
    let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3]).unwrap();

    assert!(fundamental_cycles(&path).is_empty());
    assert!(fundamental_cycles(&Graph::from_edges(0, &[], &[]).unwrap()).is_empty());
}

/// Multigraphs with self-loops and parallel edges, spread over several
/// components when the edges are few.
fn edge_arrays() -> impl Strategy<Value = (u32, Vec<u32>, Vec<u32>)> {
    (1..=10_u32).prop_flat_map(|node_count| {
        prop::collection::vec((0..node_count, 0..node_count), 0..=20).prop_map(move |edges| {
            let (sources, targets) = edges.into_iter().unzip();
            (node_count, sources, targets)
        })
    })
}

/// Confirms that `cycle` is a closed walk along distinct edges that repeats no
/// node.
fn assert_is_cycle(graph: &Graph, cycle: &[EdgeId]) {
    let distinct: BTreeSet<EdgeId> = cycle.iter().copied().collect();
    assert_eq!(distinct.len(), cycle.len(), "{cycle:?} repeats an edge");
    let [start, mut at] = graph.ends(cycle[0]);
    let mut visited: Vec<NodeId> = vec![start];
    for &edge in &cycle[1..] {
        assert!(!visited.contains(&at), "{cycle:?} repeats node {at:?}");
        visited.push(at);
        at = match graph.ends(edge) {
            [first, second] if first == at => second,
            [first, second] if second == at => first,
            _ => panic!("{cycle:?} breaks at {edge:?}"),
        };
    }
    assert_eq!(at, start, "{cycle:?} does not close");
}

/// Returns the rank over GF(2) of the cycles as edge incidence vectors.
fn rank(edge_count: u32, cycles: &[Vec<EdgeId>]) -> usize {
    let words = (edge_count as usize).div_ceil(64);
    let mut pivots: Vec<Vec<u64>> = Vec::new();
    for cycle in cycles {
        let mut row = vec![0_u64; words];
        for edge in cycle {
            row[edge.index() / 64] ^= 1 << (edge.index() % 64);
        }
        for pivot in &pivots {
            if row[leading_bit(pivot) / 64] >> (leading_bit(pivot) % 64) & 1 == 1 {
                row.iter_mut()
                    .zip(pivot)
                    .for_each(|(bits, pivot_bits)| *bits ^= pivot_bits);
            }
        }
        if row.iter().any(|&bits| bits != 0) {
            pivots.push(row);
        }
    }
    pivots.len()
}

fn leading_bit(row: &[u64]) -> usize {
    let word = row.iter().position(|&bits| bits != 0).expect("a pivot row is not zero");
    word * 64 + row[word].trailing_zeros() as usize
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_basis_has_one_independent_cycle_per_edge_outside_a_spanning_forest(
        (node_count, sources, targets) in edge_arrays()
    ) {
        let graph = Graph::from_edges(node_count, &sources, &targets).unwrap();

        let cycles = fundamental_cycles(&graph);

        let expected = graph.edge_count() + components(&graph).count - graph.node_count();
        prop_assert_eq!(cycles.len(), expected as usize);
        for cycle in &cycles {
            assert_is_cycle(&graph, cycle);
        }
        prop_assert_eq!(rank(graph.edge_count(), &cycles), cycles.len());
    }
}
