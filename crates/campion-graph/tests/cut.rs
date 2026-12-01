//! The public behaviour of global minimum cuts, their checker and their oracle.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_graph::brute_force::{self, BruteForceError, MAX_CUT_NODES};
use campion_graph::cut::{CutError, CutOutcome, GlobalCut, Instance, Violation, global_minimum_cut};
use campion_graph::flow::{self, FlowOutcome};
use campion_graph::generators::{cycle, fill_weights, gnm, ring_of_cliques};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const INFINITE: i64 = i64::MAX;

/// The largest total of finite weights that `i64` accepts.
const LARGEST_TOTAL: i64 = (1 << 62) - 1;

fn edge(id: u32) -> EdgeId {
    EdgeId::new(id)
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn solve(graph: &Graph, weights: &[i64]) -> CutOutcome<i64> {
    global_minimum_cut(&Instance::new(graph, weights).unwrap())
}

fn optimal(graph: &Graph, weights: &[i64]) -> GlobalCut<i64> {
    match solve(graph, weights) {
        CutOutcome::Optimal(found) => found,
        CutOutcome::Infeasible { edges } => panic!("infeasible with edges {edges:?}"),
    }
}

/// Adds up the edges that cross `side` straight from the input, sharing nothing with
/// the solver or the checker.
fn recomputed_value(graph: &Graph, weights: &[i64], side: &[bool]) -> i64 {
    let mut value = 0;
    for (index, [first, second]) in graph.edges().iter().enumerate() {
        if side[first.index()] != side[second.index()] {
            assert_ne!(weights[index], INFINITE, "the cut crosses an infinite edge");
            value += weights[index];
        }
    }
    value
}

/// Returns the smallest s-t cut from Dinic over all pairs of nodes, or `None` if an
/// infinite path joins every pair.
fn smallest_cut_over_all_pairs(graph: &Graph, weights: &[i64]) -> Option<i64> {
    let nodes = || (0..graph.node_count()).map(NodeId::new);
    let mut smallest = None;
    for source in nodes() {
        for sink in nodes().filter(|&sink| source < sink) {
            let instance = flow::Instance::undirected(graph, weights, source, sink).unwrap();
            if let FlowOutcome::Optimal(found) = flow::maximum_flow(&instance) {
                smallest = Some(smallest.map_or(found.value, |lowest: i64| lowest.min(found.value)));
            }
        }
    }
    smallest
}

/// A small multigraph with self-loops, zero weights and infinite weights.
#[derive(Debug, Clone)]
struct Case {
    graph: Graph,
    weights: Vec<i64>,
}

impl Case {
    fn permuted(&self, salt: u64) -> Self {
        let order = shuffled(self.weights.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&position| {
                let [first, second] = self.graph.edges()[position];
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        Self {
            graph: graph(self.graph.node_count(), &ends),
            weights: order.iter().map(|&position| self.weights[position]).collect(),
        }
    }

    fn value(&self) -> Option<i64> {
        match solve(&self.graph, &self.weights) {
            CutOutcome::Optimal(found) => Some(found.value),
            CutOutcome::Infeasible { .. } => None,
        }
    }
}

fn cases() -> impl Strategy<Value = Case> {
    (2u32..=7).prop_flat_map(|nodes| {
        let weight = prop_oneof![8 => 0..=9i64, 1 => Just(INFINITE)];
        prop::collection::vec((0..nodes, 0..nodes, weight), 0..=16).prop_map(move |edges| {
            let ends: Vec<(u32, u32)> = edges.iter().map(|&(first, second, _)| (first, second)).collect();
            Case {
                graph: graph(nodes, &ends),
                weights: edges.iter().map(|&(_, _, weight)| weight).collect(),
            }
        })
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_value_agrees_with_the_oracle(case in cases()) {
        let instance = Instance::new(&case.graph, &case.weights).unwrap();

        prop_assert_eq!(case.value(), brute_force::global_minimum_cut(&instance).unwrap());
    }

    #[test]
    fn the_value_is_the_smallest_cut_from_dinic_over_all_pairs(case in cases()) {
        prop_assert_eq!(case.value(), smallest_cut_over_all_pairs(&case.graph, &case.weights));
    }

    #[test]
    fn the_side_has_the_claimed_weight_when_recomputed(case in cases()) {
        if let CutOutcome::Optimal(found) = solve(&case.graph, &case.weights) {
            prop_assert_eq!(recomputed_value(&case.graph, &case.weights, &found.side), found.value);
            prop_assert!(!found.side[0]);
            prop_assert!(found.side.contains(&true));

            let instance = Instance::new(&case.graph, &case.weights).unwrap();
            let claimed = Solution::new(found.side, found.value).unwrap();
            prop_assert_eq!(instance.check(&claimed), Ok(()));
        }
    }

    #[test]
    fn an_infeasible_outcome_holds_a_spanning_tree_of_infinite_edges(case in cases()) {
        if let CutOutcome::Infeasible { edges } = solve(&case.graph, &case.weights) {
            let instance = Instance::new(&case.graph, &case.weights).unwrap();
            prop_assert_eq!(instance.check_infinite_edges(&edges), Ok(()));
            prop_assert_eq!(edges.len() as u32, case.graph.node_count() - 1);
            prop_assert!(edges.is_sorted());
        }
    }

    #[test]
    fn permuting_the_edges_keeps_the_value(case in cases(), salt in any::<u64>()) {
        prop_assert_eq!(case.permuted(salt).value(), case.value());
    }

    #[test]
    fn a_repeated_call_returns_the_same_result(case in cases()) {
        prop_assert_eq!(solve(&case.graph, &case.weights), solve(&case.graph, &case.weights));
    }

    #[test]
    fn integer_weights_give_the_same_cut_in_f64(case in cases()) {
        let weights: Vec<f64> = case
            .weights
            .iter()
            .map(|&weight| if weight == INFINITE { f64::INFINITY } else { weight as f64 })
            .collect();
        let instance = Instance::new(&case.graph, &weights).unwrap();

        match (global_minimum_cut(&instance), solve(&case.graph, &case.weights)) {
            (CutOutcome::Optimal(float), CutOutcome::Optimal(integer)) => {
                prop_assert_eq!(float.side, integer.side);
                prop_assert_eq!(float.value, integer.value as f64);
            }
            (CutOutcome::Infeasible { edges: float }, CutOutcome::Infeasible { edges: integer }) => {
                prop_assert_eq!(float, integer);
            }
            (float, integer) => prop_assert!(false, "{:?} differs from {:?}", float, integer),
        }
    }
}

#[test]
fn the_papers_example_needs_a_cut_of_several_nodes() {
    let ends = [
        (0, 1),
        (0, 4),
        (1, 2),
        (1, 4),
        (1, 5),
        (2, 3),
        (2, 6),
        (3, 6),
        (3, 7),
        (4, 5),
        (5, 6),
        (6, 7),
    ];
    let weights = [2, 3, 3, 2, 2, 4, 2, 2, 2, 3, 1, 3];

    let found = optimal(&graph(8, &ends), &weights);

    assert_eq!(found.value, 4);
    assert_eq!(found.side, [false, false, true, true, false, false, true, true]);
}

#[test]
fn generated_graphs_agree_with_dinic_over_all_pairs() {
    for seed in 0..10 {
        let graph = gnm(12, 24, seed).unwrap();
        let mut weights = vec![0; graph.edge_count() as usize];
        fill_weights(&mut weights, 1..=50, seed + 100).unwrap();

        let found = optimal(&graph, &weights);

        assert_eq!(Some(found.value), smallest_cut_over_all_pairs(&graph, &weights));
    }
}

#[test]
fn a_ring_of_cliques_is_cut_at_its_two_lightest_links() {
    let graph = ring_of_cliques(5, 4, 1, 7).unwrap();
    let mut weights = vec![50; graph.edge_count() as usize];
    let first_bridge = weights.len() - 5;
    weights[first_bridge..].copy_from_slice(&[9, 1, 9, 2, 9]);

    let found = optimal(&graph, &weights);

    // Links 1 and 3 separate cliques 2 and 3 from the rest.
    assert_eq!(found.value, 3);
    let expected: Vec<bool> = (0..20).map(|node| (8..16).contains(&node)).collect();
    assert_eq!(found.side, expected);
}

#[test]
fn a_cycle_is_cut_at_its_two_lightest_edges() {
    let graph = cycle(30).unwrap();
    let mut weights = vec![0; 30];
    fill_weights(&mut weights, 10..=1000, 5).unwrap();
    let mut sorted = weights.clone();
    sorted.sort_unstable();

    assert_eq!(optimal(&graph, &weights).value, sorted[0] + sorted[1]);
}

#[test]
fn parallel_edges_add_up() {
    // Node 2 hangs by two edges of 3, which outweigh the single edge of 5 at node 0.
    let graph = graph(3, &[(0, 1), (1, 2), (1, 2)]);

    let found = optimal(&graph, &[5, 3, 3]);

    assert_eq!(found.value, 5);
    assert_eq!(found.side, [false, true, true]);
}

#[test]
fn a_disconnected_graph_has_a_cut_of_zero() {
    let graph = graph(5, &[(0, 1), (2, 3), (3, 4)]);

    let found = optimal(&graph, &[7, 7, 7]);

    assert_eq!(found.value, 0);
    assert_eq!(found.side, [false, false, true, true, true]);
}

#[test]
fn an_isolated_node_gives_a_cut_of_zero() {
    let found = optimal(&graph(3, &[(0, 1)]), &[7]);

    assert_eq!(found.value, 0);
    assert_eq!(found.side, [false, false, true]);
}

#[test]
fn a_graph_that_only_zero_edges_connect_has_a_cut_of_zero() {
    let found = optimal(&graph(4, &[(0, 1), (1, 2), (2, 3)]), &[7, 0, 7]);

    assert_eq!(found.value, 0);
    assert_eq!(found.side, [false, false, true, true]);
}

#[test]
fn a_self_loop_is_inert_whatever_its_weight() {
    let graph = graph(2, &[(0, 0), (0, 1), (1, 1)]);

    assert_eq!(optimal(&graph, &[100, 3, INFINITE]).value, 3);
}

#[test]
fn an_infinite_edge_is_never_cut() {
    // The lightest cut would split nodes 0 and 1, which the infinite edge forbids.
    let graph = graph(3, &[(0, 1), (0, 2), (1, 2)]);

    let found = optimal(&graph, &[INFINITE, 4, 5]);

    assert_eq!(found.value, 9);
    assert_eq!(found.side, [false, false, true]);
}

#[test]
fn every_cut_holding_an_infinite_edge_is_infeasible() {
    let graph = graph(3, &[(0, 1), (0, 2), (1, 2), (2, 1)]);

    let outcome = solve(&graph, &[INFINITE, 4, INFINITE, INFINITE]);

    assert_eq!(
        outcome,
        CutOutcome::Infeasible {
            edges: vec![edge(0), edge(2)]
        }
    );
}

#[test]
fn f64_accepts_infinite_and_fractional_weights() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [f64::INFINITY, 0.5];
    let instance = Instance::new(&graph, &weights).unwrap();

    let CutOutcome::Optimal(found) = global_minimum_cut(&instance) else {
        panic!("a finite cut exists");
    };

    assert_eq!(found.value, 0.5);
    assert_eq!(found.side, [false, false, true]);
}

#[test]
fn a_graph_of_fewer_than_two_nodes_has_no_cut() {
    for nodes in 0..2 {
        let graph = Graph::from_edges(nodes, &[], &[]).unwrap();

        assert_eq!(
            Instance::<i64>::new(&graph, &[]).unwrap_err(),
            CutError::TooFewNodes { nodes }
        );
    }
}

#[test]
fn entry_refuses_a_wrong_number_of_weights() {
    assert_eq!(
        Instance::new(&graph(2, &[(0, 1)]), &[1_i64, 2]).unwrap_err(),
        CutError::WeightCount {
            expected: 1,
            weights: 2
        }
    );
}

#[test]
fn entry_refuses_a_negative_weight_even_on_a_self_loop() {
    let graph = graph(2, &[(0, 1), (1, 1)]);

    assert_eq!(
        Instance::new(&graph, &[1_i64, -1]).unwrap_err(),
        CutError::InvalidWeight { edge: edge(1) }
    );
}

#[test]
fn entry_refuses_nan_and_negative_infinity() {
    let graph = graph(2, &[(0, 1)]);

    for weight in [f64::NAN, f64::NEG_INFINITY, -0.5] {
        assert_eq!(
            Instance::new(&graph, &[weight]).unwrap_err(),
            CutError::InvalidWeight { edge: edge(0) }
        );
    }
}

#[test]
fn entry_refuses_weights_whose_sum_could_overflow() {
    let graph = graph(3, &[(0, 1), (1, 2)]);

    assert!(Instance::new(&graph, &[LARGEST_TOTAL - 1, 1]).is_ok());
    assert_eq!(
        Instance::new(&graph, &[LARGEST_TOTAL, 1]).unwrap_err(),
        CutError::Overflow
    );
    assert_eq!(
        Instance::new(&graph, &[INFINITE - 1, INFINITE - 1]).unwrap_err(),
        CutError::Overflow
    );
}

#[test]
fn entry_refuses_f64_weights_past_the_margin() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let quarter = f64::MAX / 4.0;

    assert!(Instance::new(&graph, &[quarter, quarter]).is_ok());
    assert_eq!(
        Instance::new(&graph, &[quarter, 3.0 * quarter]).unwrap_err(),
        CutError::Overflow
    );
}

#[test]
fn infinite_weights_and_self_loops_do_not_count_towards_the_range() {
    let graph = graph(3, &[(0, 1), (1, 2), (2, 2)]);

    assert!(Instance::new(&graph, &[INFINITE, LARGEST_TOTAL, LARGEST_TOTAL]).is_ok());
}

#[test]
fn the_largest_total_solves_without_saturating() {
    let graph = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    let third = LARGEST_TOTAL / 3;

    assert_eq!(optimal(&graph, &[third, third, third]).value, 2 * third);
}

#[test]
fn the_checker_recomputes_a_cut_from_the_input() {
    let graph = graph(3, &[(0, 1), (1, 2), (1, 2), (2, 2)]);
    let weights = [4_i64, 1, 2, 8];
    let instance = Instance::new(&graph, &weights).unwrap();

    assert_eq!(instance.recompute_cost(&vec![false, false, true]), Ok(3));
    assert_eq!(instance.recompute_cost(&vec![true, true, false]), Ok(3));
    assert_eq!(instance.recompute_cost(&vec![false, true, true]), Ok(4));
}

#[test]
fn the_checker_refuses_a_wrong_value() {
    let graph = graph(2, &[(0, 1)]);
    let instance = Instance::new(&graph, &[4_i64]).unwrap();

    let claimed = Solution::new(vec![false, true], 3_i64).unwrap();

    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 3,
            recomputed: 4
        })
    );
}

#[test]
fn the_checker_does_not_claim_that_a_cut_is_minimum() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [4, 1];
    let instance = Instance::new(&graph, &weights).unwrap();

    let heavier = Solution::new(vec![false, true, true], 4).unwrap();

    assert_eq!(instance.check(&heavier), Ok(()));
    assert_eq!(optimal(&graph, &weights).value, 1);
}

#[test]
fn the_checker_refuses_what_is_not_a_cut() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [INFINITE, 1];
    let instance = Instance::new(&graph, &weights).unwrap();

    assert_eq!(
        instance.recompute_cost(&vec![false, true]),
        Err(Violation::SideCount { nodes: 3, flags: 2 })
    );
    assert_eq!(instance.recompute_cost(&vec![false; 3]), Err(Violation::EmptySide));
    assert_eq!(instance.recompute_cost(&vec![true; 3]), Err(Violation::EmptySide));
    assert_eq!(
        instance.recompute_cost(&vec![false, true, true]),
        Err(Violation::InfiniteCut { edge: edge(0) })
    );
}

#[test]
fn the_infinite_edge_check_refuses_a_false_proof() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [INFINITE, 1];
    let instance = Instance::new(&graph, &weights).unwrap();

    assert_eq!(
        instance.check_infinite_edges(&[edge(0), edge(1)]),
        Err(Violation::FiniteEdge { edge: edge(1) })
    );
    assert_eq!(
        instance.check_infinite_edges(&[edge(2)]),
        Err(Violation::UnknownEdge { edge: edge(2) })
    );
    assert_eq!(instance.check_infinite_edges(&[edge(0)]), Err(Violation::NotConnected));
    assert_eq!(instance.check_infinite_edges(&[]), Err(Violation::NotConnected));
}

#[test]
fn the_oracle_finds_the_lowest_cut_that_avoids_infinite_edges() {
    let graph = graph(3, &[(0, 1), (0, 2), (1, 2)]);

    let finite = Instance::new(&graph, &[1_i64, 2, 3]).unwrap();
    assert_eq!(brute_force::global_minimum_cut(&finite), Ok(Some(3)));

    let forced = [INFINITE, 2, 3];
    let forced = Instance::new(&graph, &forced).unwrap();
    assert_eq!(brute_force::global_minimum_cut(&forced), Ok(Some(5)));

    let closed = [INFINITE, INFINITE, 3];
    let closed = Instance::new(&graph, &closed).unwrap();
    assert_eq!(brute_force::global_minimum_cut(&closed), Ok(None));
}

#[test]
fn the_oracle_refuses_too_many_nodes() {
    let graph = Graph::from_edges(MAX_CUT_NODES + 1, &[], &[]).unwrap();
    let instance = Instance::<i64>::new(&graph, &[]).unwrap();

    assert_eq!(
        brute_force::global_minimum_cut(&instance),
        Err(BruteForceError::TooManyCutNodes {
            nodes: MAX_CUT_NODES + 1
        })
    );
}

#[test]
fn errors_and_violations_read_as_sentences() {
    assert_eq!(
        CutError::TooFewNodes { nodes: 1 }.to_string(),
        "a graph of 1 nodes has no cut"
    );
    assert_eq!(Violation::EmptySide.to_string(), "one side of the cut is empty");
}
