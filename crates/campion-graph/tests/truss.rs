//! Truss numbers against the deletion oracle on multigraphs and digraphs, the checker
//! against the peeling and against wrong results, and truss numbers under relabelling.

use campion_graph::truss::{self, TrussDecomposition, Violation};
use campion_graph::{Digraph, Graph, NodeId, SimpleGraph, brute_force};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely.
fn multigraph_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=4 * nodes as usize);
        (Just(nodes), pairs)
    })
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Vec<(u32, u32)> {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

fn check(simple: &SimpleGraph, decomposition: &TrussDecomposition) -> Result<(), Violation> {
    truss::Instance::new(simple).check_decomposition(
        &decomposition.truss_numbers,
        &decomposition.order,
        decomposition.max_truss,
    )
}

fn pair(first: u32, second: u32) -> [NodeId; 2] {
    [NodeId::new(first), NodeId::new(second)]
}

/// The complete graph on four nodes, with each pair's edge in ascending order.
fn complete_four() -> Graph {
    graph(4, &[(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)])
}

#[test]
fn loops_and_parallel_edges_take_their_pair_s_number() {
    // A triangle 0, 1, 2 with a pendant node 3 on node 2, a parallel and an opposite
    // edge, and self-loops.
    let noisy = graph(4, &[(0, 1), (1, 0), (1, 2), (2, 2), (2, 0), (0, 2), (2, 3), (3, 3)]);
    let simple = SimpleGraph::new(&noisy);

    let decomposition = truss::truss_decomposition(&simple);
    let expected = [Some(3), Some(3), Some(3), None, Some(3), Some(3), Some(2), None];
    assert_eq!(decomposition.truss_numbers, expected);
    assert_eq!(decomposition.order[0], pair(2, 3));
    assert_eq!(decomposition.order.len(), 4);
    assert_eq!(decomposition.max_truss, 3);
    assert_eq!(check(&simple, &decomposition), Ok(()));
}

#[test]
fn a_complete_graph_is_one_truss() {
    let decomposition = truss::truss_decomposition(&SimpleGraph::new(&complete_four()));

    assert_eq!(decomposition.truss_numbers, [Some(4); 6]);
    assert_eq!(decomposition.max_truss, 4);
}

#[test]
fn a_graph_without_pairs_has_largest_truss_zero() {
    let loops = SimpleGraph::new(&graph(2, &[(0, 0), (1, 1)]));

    let decomposition = truss::truss_decomposition(&loops);
    assert_eq!(decomposition.truss_numbers, [None, None]);
    assert!(decomposition.order.is_empty());
    assert_eq!(decomposition.max_truss, 0);
    assert_eq!(check(&loops, &decomposition), Ok(()));
}

#[test]
fn a_digraph_decomposes_the_underlying_undirected_graph() {
    // A directed cycle 0 → 1 → 2 → 0, with opposite edges between 0 and 1, and a loop.
    let cycle = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 0), (2, 2)]);

    let decomposition = truss::truss_decomposition(&SimpleGraph::underlying(&cycle));
    assert_eq!(decomposition.truss_numbers, [Some(3), Some(3), Some(3), Some(3), None]);
}

#[test]
fn the_checker_rejects_a_truss_number_that_is_too_low() {
    let simple = SimpleGraph::new(&complete_four());
    let mut claimed = truss::truss_decomposition(&simple);
    // Pair 0-1, edge 0, claimed in the 3-truss only and moved first so that numbers
    // never fall. Without it, the other pairs are no 4-truss, so the first of them is
    // the one the checker refuses.
    claimed.truss_numbers[0] = Some(3);
    let position = claimed.order.iter().position(|&entry| entry == pair(0, 1)).unwrap();
    claimed.order[..=position].rotate_right(1);

    assert_eq!(
        check(&simple, &claimed),
        Err(Violation::TooLittleSupport { pair: pair(0, 2) })
    );
}

#[test]
fn the_checker_rejects_a_truss_number_that_is_too_high() {
    let simple = SimpleGraph::new(&complete_four());
    let mut claimed = truss::truss_decomposition(&simple);
    // Pair 2-3, edge 5, claimed in a 5-truss, and moved last so that numbers never fall.
    claimed.truss_numbers[5] = Some(5);
    claimed.max_truss = 5;
    let position = claimed.order.iter().position(|&entry| entry == pair(2, 3)).unwrap();
    claimed.order[position..].rotate_left(1);

    assert_eq!(
        check(&simple, &claimed),
        Err(Violation::TooLittleSupport { pair: pair(2, 3) })
    );
}

#[test]
fn the_checker_rejects_a_reordered_peeling() {
    // The triangle of the first test, whose pendant pair 2-3 goes first.
    let simple = SimpleGraph::new(&graph(4, &[(0, 1), (1, 2), (2, 0), (2, 3)]));
    let mut claimed = truss::truss_decomposition(&simple);
    assert_eq!(check(&simple, &claimed), Ok(()));

    claimed.order.rotate_left(1);
    assert_eq!(
        check(&simple, &claimed),
        Err(Violation::FallingTrussNumber { pair: pair(2, 3) })
    );
}

#[test]
fn the_checker_rejects_a_peeling_that_removes_a_pair_too_early() {
    // Two triangles 0, 1, 2 and 1, 2, 3 share the pair 1-2, which has support two until
    // one of the others goes, so every pair has truss number 3, but 1-2 cannot go first.
    let simple = SimpleGraph::new(&graph(4, &[(0, 1), (0, 2), (1, 2), (1, 3), (2, 3)]));
    let mut claimed = truss::truss_decomposition(&simple);
    assert_eq!(claimed.truss_numbers, [Some(3); 5]);

    let position = claimed.order.iter().position(|&entry| entry == pair(1, 2)).unwrap();
    claimed.order[..=position].rotate_right(1);
    assert_eq!(
        check(&simple, &claimed),
        Err(Violation::TooMuchSupportWhenRemoved { pair: pair(1, 2) })
    );
}

#[test]
fn the_checker_rejects_malformed_results() {
    let simple = SimpleGraph::new(&graph(3, &[(0, 1), (1, 0), (2, 2)]));
    let valid = truss::truss_decomposition(&simple);
    let with_numbers = |truss_numbers: &[Option<u32>]| {
        truss::Instance::new(&simple).check_decomposition(truss_numbers, &valid.order, valid.max_truss)
    };
    let with_order = |order: &[[NodeId; 2]]| {
        truss::Instance::new(&simple).check_decomposition(&valid.truss_numbers, order, valid.max_truss)
    };
    let edge = campion_graph::EdgeId::new;

    assert_eq!(valid.truss_numbers, [Some(2), Some(2), None]);
    assert_eq!(
        with_numbers(&[Some(2), Some(2)]),
        Err(Violation::EntryCount { edges: 3, entries: 2 })
    );
    assert_eq!(
        with_numbers(&[None, Some(2), None]),
        Err(Violation::MissingTrussNumber { edge: edge(0) })
    );
    assert_eq!(
        with_numbers(&[Some(1), Some(1), None]),
        Err(Violation::TrussNumberBelowTwo { edge: edge(0) })
    );
    assert_eq!(
        with_numbers(&[Some(2), Some(3), None]),
        Err(Violation::UnequalParallelEdges { edge: edge(1) })
    );
    assert_eq!(
        with_numbers(&[Some(2), Some(2), Some(2)]),
        Err(Violation::TrussNumberOfLoop { edge: edge(2) })
    );
    assert_eq!(with_order(&[]), Err(Violation::OrderLength { pairs: 1, entries: 0 }));
    assert_eq!(
        with_order(&[pair(1, 2)]),
        Err(Violation::UnknownPair { pair: pair(1, 2) })
    );
    assert_eq!(
        with_order(&[pair(5, 0)]),
        Err(Violation::UnknownPair { pair: pair(5, 0) })
    );
    assert_eq!(with_order(&[pair(1, 0)]), Ok(()));
    let instance = truss::Instance::new(&simple);
    assert_eq!(
        instance.check_decomposition(&valid.truss_numbers, &valid.order, 3),
        Err(Violation::WrongMaxTruss { claimed: 3, largest: 2 })
    );
}

#[test]
fn the_checker_rejects_a_repeated_pair() {
    let simple = SimpleGraph::new(&graph(3, &[(0, 1), (1, 2)]));
    let valid = truss::truss_decomposition(&simple);

    let repeated = [pair(0, 1), pair(1, 0)];
    assert_eq!(
        truss::Instance::new(&simple).check_decomposition(&valid.truss_numbers, &repeated, 2),
        Err(Violation::RepeatedPair { pair: pair(1, 0) })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn graph_truss_numbers_match_the_oracle_and_pass_the_checker((nodes, pairs) in multigraph_pairs(10)) {
        let graph = graph(nodes, &pairs);
        let simple = SimpleGraph::new(&graph);

        let decomposition = truss::truss_decomposition(&simple);
        prop_assert_eq!(&decomposition.truss_numbers, &brute_force::truss_numbers(&graph));
        prop_assert_eq!(check(&simple, &decomposition), Ok(()));
    }

    #[test]
    fn digraph_truss_numbers_match_the_oracle_and_pass_the_checker((nodes, pairs) in multigraph_pairs(10)) {
        let simple = SimpleGraph::underlying(&digraph(nodes, &pairs));

        let decomposition = truss::truss_decomposition(&simple);
        prop_assert_eq!(&decomposition.truss_numbers, &brute_force::truss_numbers(&graph(nodes, &pairs)));
        prop_assert_eq!(check(&simple, &decomposition), Ok(()));
    }

    /// Truss numbers are unique, so a sound checker refuses any single pair moved by one,
    /// wherever the order places it.
    #[test]
    fn the_checker_rejects_any_pair_moved_by_one(
        (nodes, pairs) in multigraph_pairs(10),
        choice: prop::sample::Index,
        raise: bool,
    ) {
        let simple = SimpleGraph::new(&graph(nodes, &pairs));
        let mut claimed = truss::truss_decomposition(&simple);
        let numbered: Vec<usize> = (0..claimed.truss_numbers.len())
            .filter(|&edge| claimed.truss_numbers[edge].is_some_and(|number| raise || number > 2))
            .collect();
        prop_assume!(!numbered.is_empty());
        let (first, second) = pairs[numbered[choice.index(numbered.len())]];
        for (edge, &(source, target)) in pairs.iter().enumerate() {
            if (source, target) == (first, second) || (target, source) == (first, second) {
                let number = claimed.truss_numbers[edge].as_mut().unwrap();
                *number = if raise { *number + 1 } else { *number - 1 };
            }
        }
        claimed.max_truss = claimed.truss_numbers.iter().flatten().copied().max().unwrap();

        prop_assert!(check(&simple, &claimed).is_err());
    }

    #[test]
    fn relabelling_leaves_each_edge_s_truss_number((nodes, pairs) in multigraph_pairs(12), salt: u64) {
        let new_ids = shuffled(nodes as usize, salt);
        let before = truss::truss_decomposition(&SimpleGraph::new(&graph(nodes, &pairs)));
        let after = truss::truss_decomposition(&SimpleGraph::new(&graph(nodes, &relabelled(&pairs, &new_ids))));

        prop_assert_eq!(after.truss_numbers, before.truss_numbers);
        prop_assert_eq!(after.max_truss, before.max_truss);
    }
}
