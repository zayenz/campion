//! The public behaviour of minimum weight perfect matching, its checks and its oracle.

use campion_core::{HalvableCost, SolutionChecker};
use campion_graph::brute_force::{MAX_EDGES, minimum_perfect_matching};
use campion_graph::matching::{
    Blossom, Duals, Instance, PerfectMatchingOutcome, Violation, WeightError, WeightedInstance, WeightedMatching,
    maximum_cardinality_matching, minimum_weight_perfect_matching,
};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn optimal<C: HalvableCost>(graph: &Graph, weights: &[C]) -> WeightedMatching<C> {
    match minimum_weight_perfect_matching(graph, weights).unwrap() {
        PerfectMatchingOutcome::Optimal(matching) => matching,
        PerfectMatchingOutcome::Infeasible { barrier } => panic!("no perfect matching, barrier {barrier:?}"),
    }
}

fn barrier_of<C: HalvableCost>(graph: &Graph, weights: &[C]) -> Vec<NodeId> {
    match minimum_weight_perfect_matching(graph, weights).unwrap() {
        PerfectMatchingOutcome::Optimal(matching) => panic!("perfect matching {:?}", matching.edges),
        PerfectMatchingOutcome::Infeasible { barrier } => barrier,
    }
}

/// Solves on `i64`, and confirms the result by its own certificate.
fn certified(graph: &Graph, weights: &[i64]) -> WeightedMatching<i64> {
    let matching = optimal(graph, weights);
    let instance = WeightedInstance::new(graph, weights).unwrap();
    assert_eq!(instance.check_minimum_perfect(&matching.edges, &matching.duals), Ok(()));
    matching
}

/// Asserts that the solve reports no perfect matching with a witness that passes.
fn assert_infeasible(graph: &Graph, weights: &[i64]) {
    let barrier = barrier_of(graph, weights);
    let instance = WeightedInstance::new(graph, weights).unwrap();
    assert_eq!(instance.check_no_perfect_matching(&barrier), Ok(()));
}

/// A four-cycle whose lighter pair of edges differs from its pair of maximum cardinality.
fn cycle() -> Graph {
    graph(4, &[(0, 1), (1, 2), (2, 3), (3, 0)])
}

const CYCLE_WEIGHTS: [i64; 4] = [1, 3, 8, 4];

/// Two triangles joined by a bridge, which every perfect matching must use.
fn triangles() -> Graph {
    graph(6, &[(0, 1), (1, 2), (2, 0), (3, 4), (4, 5), (5, 3), (2, 3)])
}

#[test]
fn the_lighter_perfect_matching_is_chosen() {
    let matching = certified(&cycle(), &CYCLE_WEIGHTS);

    assert_eq!(matching.edges, edges(&[1, 3]));
    assert_eq!(matching.weight, 7);
}

#[test]
fn the_result_weighs_the_original_weights() {
    let matching = certified(&cycle(), &[-1, -3, -8, -4]);

    assert_eq!(matching.edges, edges(&[0, 2]));
    assert_eq!(matching.weight, -9);
}

#[test]
fn mates_name_the_matched_arcs() {
    let graph = cycle();
    let matching = certified(&graph, &CYCLE_WEIGHTS);

    let mate_of_node_2 = matching.mates[2].unwrap();
    assert_eq!(mate_of_node_2.edge(), EdgeId::new(1));
    assert_eq!(graph.head(mate_of_node_2), NodeId::new(1));
    assert_eq!(matching.mates.iter().flatten().count(), 4);
}

#[test]
fn a_heavy_edge_is_taken_when_only_it_completes_the_matching() {
    let graph = triangles();
    let matching = certified(&graph, &[1, 50, 50, 50, 1, 50, 100]);

    assert_eq!(matching.edges, edges(&[0, 4, 6]));
    assert_eq!(matching.weight, 102);
}

#[test]
fn the_empty_graph_has_a_perfect_matching_of_no_edges() {
    let matching = certified(&graph(0, &[]), &[]);

    assert!(matching.edges.is_empty());
    assert_eq!(matching.weight, 0);
}

#[test]
fn the_lighter_of_parallel_edges_is_matched() {
    let matching = certified(&graph(2, &[(0, 1), (0, 1)]), &[5, 2]);

    assert_eq!(matching.edges, edges(&[1]));
}

#[test]
fn an_absent_edge_is_never_matched() {
    let matching = certified(&cycle(), &[1, i64::MAX, 8, i64::MAX]);

    assert_eq!(matching.edges, edges(&[0, 2]));
    assert_eq!(matching.weight, 9);
}

#[test]
fn infinite_float_weights_stay_absent() {
    let matching = optimal(&cycle(), &[1.0, f64::INFINITY, 8.0, f64::INFINITY]);

    assert_eq!(matching.edges, edges(&[0, 2]));
    assert_eq!(matching.weight, 9.0);
}

#[test]
fn an_odd_number_of_nodes_is_infeasible() {
    assert_infeasible(&graph(3, &[(0, 1), (1, 2), (2, 0)]), &[1, 1, 1]);
}

#[test]
fn a_star_is_infeasible_by_its_centre() {
    let star = graph(4, &[(1, 0), (1, 2), (1, 3)]);

    assert_eq!(barrier_of(&star, &[1, 1, 1]), nodes(&[1]));
    assert_infeasible(&star, &[1, 1, 1]);
}

#[test]
fn an_isolated_node_is_infeasible() {
    assert_infeasible(&graph(4, &[(0, 1), (1, 2), (2, 0)]), &[1, 1, 1]);
}

#[test]
fn a_node_with_only_a_self_loop_is_infeasible() {
    assert_infeasible(&graph(2, &[(0, 0), (1, 1)]), &[1, 1]);
}

#[test]
fn absent_edges_can_rule_out_a_perfect_matching() {
    assert_infeasible(&cycle(), &[i64::MAX, i64::MAX, 1, 1]);
}

#[test]
fn infeasibility_on_floats_carries_a_proof() {
    let weights = [0.1, 0.2, f64::INFINITY, f64::INFINITY];
    let graph = cycle();

    let barrier = barrier_of(&graph, &weights);

    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(instance.check_no_perfect_matching(&barrier), Ok(()));
}

#[test]
fn a_barrier_check_refuses_a_graph_with_a_perfect_matching() {
    let graph = cycle();
    let instance = WeightedInstance::new(&graph, &CYCLE_WEIGHTS).unwrap();

    for barrier in [nodes(&[]), nodes(&[0]), nodes(&[0, 2]), nodes(&[0, 1, 2, 3])] {
        assert!(matches!(
            instance.check_no_perfect_matching(&barrier),
            Err(Violation::BarrierAllowsPerfect { .. })
        ));
    }
}

#[test]
fn a_barrier_check_refuses_a_wrong_barrier_of_an_infeasible_graph() {
    let star = graph(4, &[(1, 0), (1, 2), (1, 3)]);
    let weights = [1_i64, 1, 1];
    let instance = WeightedInstance::new(&star, &weights).unwrap();

    assert_eq!(
        instance.check_no_perfect_matching(&nodes(&[])),
        Err(Violation::BarrierAllowsPerfect { bound: 2, nodes: 4 })
    );
    assert_eq!(
        instance.check_no_perfect_matching(&nodes(&[1, 1])),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_no_perfect_matching(&nodes(&[9])),
        Err(Violation::UnknownNode { node: NodeId::new(9) })
    );
}

#[test]
fn a_barrier_check_counts_finite_edges_alone() {
    let graph = cycle();
    let weights = [i64::MAX, i64::MAX, 1, 1];
    let finite = WeightedInstance::new(&graph, &weights).unwrap();
    let every_edge_finite = WeightedInstance::new(&graph, &CYCLE_WEIGHTS).unwrap();
    let barrier = barrier_of(&graph, &weights);

    assert_eq!(finite.check_no_perfect_matching(&barrier), Ok(()));
    assert!(every_edge_finite.check_no_perfect_matching(&barrier).is_err());
}

#[test]
fn an_unweighted_barrier_check_takes_the_same_witness() {
    let star = graph(4, &[(1, 0), (1, 2), (1, 3)]);

    assert_eq!(Instance::new(&star).check_no_perfect_matching(&nodes(&[1])), Ok(()));
    assert!(Instance::new(&cycle()).check_no_perfect_matching(&nodes(&[1])).is_err());
}

#[test]
fn the_certificate_refuses_a_heavier_perfect_matching() {
    let graph = cycle();
    let matching = certified(&graph, &CYCLE_WEIGHTS);

    let instance = WeightedInstance::new(&graph, &CYCLE_WEIGHTS).unwrap();
    assert!(matches!(
        instance.check_minimum_perfect(&edges(&[0, 2]), &matching.duals),
        Err(Violation::SlackOnMatched { .. })
    ));
}

#[test]
fn the_certificate_refuses_a_matching_that_is_not_perfect() {
    let graph = cycle();
    let matching = certified(&graph, &CYCLE_WEIGHTS);

    let instance = WeightedInstance::new(&graph, &CYCLE_WEIGHTS).unwrap();
    assert_eq!(
        instance.check_minimum_perfect(&edges(&[1]), &matching.duals),
        Err(Violation::NotPerfect { matching: 1, nodes: 4 })
    );
}

/// A claim of the heaviest pair, with duals that prove it for the weights as given. Those
/// are the duals of the wrong problem, so the check must refuse them.
#[test]
fn the_certificate_refuses_duals_of_the_unnegated_weights() {
    let graph = cycle();
    let largest = maximum_cardinality_matching(&graph, &CYCLE_WEIGHTS).unwrap().matching;
    assert_eq!(largest.edges, edges(&[0, 2]));

    let instance = WeightedInstance::new(&graph, &CYCLE_WEIGHTS).unwrap();
    assert!(instance.check_minimum_perfect(&largest.edges, &largest.duals).is_err());
}

#[test]
fn a_certificate_without_its_blossoms_is_refused() {
    let graph = triangles();
    let weights = [-10, -10, -10, -10, -10, -10, -1];
    let matching = certified(&graph, &weights);
    assert!(!matching.duals.blossoms.is_empty());

    let no_blossoms = Duals {
        doubled_nodes: matching.duals.doubled_nodes.clone(),
        blossoms: Vec::new(),
    };

    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert!(instance.check_minimum_perfect(&matching.edges, &no_blossoms).is_err());
}

/// The claim leaves triangle 0-1-2 with no matched edge inside, though its blossom has a
/// positive dual. Every slack is in order, so only fullness can refuse the claim, and the
/// claim is wrong: edges 0, 5 and 6 weigh -1.
#[test]
fn a_blossom_that_is_not_full_is_refused() {
    let graph = graph(6, &[(0, 1), (1, 2), (2, 0), (0, 3), (1, 4), (2, 5), (3, 4)]);
    let weights = [-1, -1, -1, 0, 0, 0, 0];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 6],
        blossoms: vec![Blossom {
            nodes: nodes(&[0, 1, 2]),
            dual: 1,
        }],
    };

    assert_eq!(
        instance.check_minimum_perfect(&edges(&[3, 4, 5]), &duals),
        Err(Violation::NotFull { blossom: 0 })
    );
    assert_eq!(certified(&graph, &weights).weight, -1);
}

#[test]
fn the_range_rule_is_the_rule_of_the_other_modes() {
    let pair = graph(2, &[(0, 1)]);
    let limit = 1_i64 << 58;

    for weight in [limit - 1, -(limit - 1)] {
        assert_eq!(certified(&pair, &[weight]).weight, weight);
    }
    for weight in [limit, -limit] {
        assert_eq!(
            minimum_weight_perfect_matching(&pair, &[weight]),
            Err(WeightError::Overflow)
        );
    }
}

/// `-i64::MAX` negates to the infinite weight of an absent edge, and `i64::MIN` saturates
/// there, so a solve that negated first would drop the edge and report a wrong outcome.
#[test]
fn weights_that_negate_to_infinity_are_refused_and_not_dropped() {
    let pair = graph(2, &[(0, 1)]);

    for weight in [-i64::MAX, i64::MIN] {
        assert_eq!(
            minimum_weight_perfect_matching(&pair, &[weight]),
            Err(WeightError::Overflow)
        );
    }
}

#[test]
fn a_refusal_comes_before_a_verdict_of_infeasible() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);

    assert_eq!(
        minimum_weight_perfect_matching(&triangle, &[1, 1, i64::MIN]),
        Err(WeightError::Overflow)
    );
}

#[test]
fn float_weights_near_the_top_of_the_range_are_refused() {
    let pair = graph(2, &[(0, 1)]);

    for weight in [f64::MAX, -f64::MAX] {
        assert_eq!(
            minimum_weight_perfect_matching(&pair, &[weight]),
            Err(WeightError::Overflow)
        );
    }
}

#[test]
fn self_loops_do_not_count_towards_the_range() {
    let graph = graph(2, &[(0, 0), (0, 1), (1, 1)]);

    let matching = certified(&graph, &[i64::MIN, 3, -i64::MAX]);

    assert_eq!(matching.edges, edges(&[1]));
}

#[test]
fn invalid_input_is_refused() {
    let pair = graph(2, &[(0, 1)]);

    assert_eq!(
        minimum_weight_perfect_matching(&pair, &[1, 2]),
        Err(WeightError::WeightCount { edges: 1, weights: 2 })
    );
    for weight in [f64::NAN, f64::NEG_INFINITY] {
        assert_eq!(
            minimum_weight_perfect_matching(&pair, &[weight]),
            Err(WeightError::InvalidWeight { edge: EdgeId::new(0) })
        );
    }
}

/// The negation of `check_minimum_perfect`'s weight must not saturate its sums silently.
#[test]
fn the_check_refuses_weights_beyond_its_range() {
    let pair = graph(2, &[(0, 1)]);
    let weights = [i64::MIN];
    let instance = WeightedInstance::new(&pair, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![i64::MAX - 1, i64::MAX - 1],
        blossoms: Vec::new(),
    };

    assert_eq!(
        instance.check_minimum_perfect(&edges(&[0]), &duals),
        Err(Violation::SlackRange { edge: EdgeId::new(0) })
    );
}

#[test]
fn integer_valued_floats_agree_with_integers() {
    let graph = triangles();
    let weights = [3, 7, 2, 9, 4, 1, 6];
    let floats: Vec<f64> = weights.iter().map(|&weight| weight as f64).collect();

    let exact = certified(&graph, &weights);
    let rounded = optimal(&graph, &floats);

    assert_eq!(rounded.edges, exact.edges);
    assert_eq!(rounded.weight, exact.weight as f64);
    let instance = WeightedInstance::new(&graph, &floats).unwrap();
    assert_eq!(instance.check_minimum_perfect(&rounded.edges, &rounded.duals), Ok(()));
}

/// Weights by a salt, mixing signs, repeats, and some infinite ones to thin the graph.
fn generated_weights(count: usize, salt: u64) -> Vec<i64> {
    let mut state = salt | 1;
    (0..count)
        .map(|_| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let draw = (state >> 33) as i64;
            if draw % 7 == 0 { i64::MAX } else { draw % 41 - 20 }
        })
        .collect()
}

/// A graph on an even number of nodes, at most 26 edges in all. `planted` pairs off the
/// nodes, so the graph has a perfect matching unless their weights come out infinite.
fn even_ends() -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1_u32..=5).prop_flat_map(|pairs| {
        let nodes = 2 * pairs;
        let planted: Vec<(u32, u32)> = (0..pairs).map(|pair| (2 * pair, 2 * pair + 1)).collect();
        vec((0..nodes, 0..nodes), 0..16).prop_map(move |extra| {
            let mut ends = planted.clone();
            ends.extend(extra);
            (nodes, ends)
        })
    })
}

/// Sparse graphs of any parity, most of which have no perfect matching.
fn sparse_ends() -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1_u32..=9).prop_flat_map(|nodes| vec((0..nodes, 0..nodes), 0..12).prop_map(move |ends| (nodes, ends)))
}

/// Compares the solve with the oracle, and confirms the certificate of either outcome.
fn assert_agrees_with_oracle(graph: &Graph, weights: &[i64]) {
    let instance = WeightedInstance::new(graph, weights).unwrap();
    let outcome = minimum_weight_perfect_matching(graph, weights).unwrap();
    match (outcome, minimum_perfect_matching(graph, weights).unwrap()) {
        (PerfectMatchingOutcome::Optimal(matching), Some(best)) => {
            assert_eq!(matching.weight, best.weight);
            assert_eq!(instance.check_minimum_perfect(&matching.edges, &matching.duals), Ok(()));
        }
        (PerfectMatchingOutcome::Infeasible { barrier }, None) => {
            assert_eq!(instance.check_no_perfect_matching(&barrier), Ok(()));
        }
        (outcome, best) => panic!("the solve gave {outcome:?} and the oracle {best:?}"),
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn agrees_with_brute_force_on_even_graphs((nodes, ends) in even_ends(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        assert_agrees_with_oracle(&graph, &generated_weights(ends.len(), salt));
    }

    #[test]
    fn agrees_with_brute_force_when_every_edge_is_finite((nodes, ends) in even_ends(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights: Vec<i64> = generated_weights(ends.len(), salt)
            .into_iter()
            .map(|weight| if weight == i64::MAX { 0 } else { weight })
            .collect();
        assert_agrees_with_oracle(&graph, &weights);
        let matching = optimal(&graph, &weights);
        prop_assert_eq!(2 * matching.edges.len(), nodes as usize);
    }

    #[test]
    fn agrees_with_brute_force_on_sparse_graphs((nodes, ends) in sparse_ends(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        assert_agrees_with_oracle(&graph, &generated_weights(ends.len(), salt));
    }

    #[test]
    fn a_repeated_solve_gives_the_same_result((nodes, ends) in even_ends(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights = generated_weights(ends.len(), salt);
        prop_assert_eq!(
            minimum_weight_perfect_matching(&graph, &weights),
            minimum_weight_perfect_matching(&graph, &weights)
        );
    }

    #[test]
    fn matches_maximum_cardinality_on_negated_weights((nodes, ends) in even_ends(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights: Vec<i64> = generated_weights(ends.len(), salt)
            .into_iter()
            .map(|weight| if weight == i64::MAX { 1 } else { weight })
            .collect();
        let negated: Vec<i64> = weights.iter().map(|weight| -weight).collect();

        let perfect = optimal(&graph, &weights);
        let largest = maximum_cardinality_matching(&graph, &negated).unwrap().matching;

        prop_assert_eq!(perfect.edges, largest.edges);
        prop_assert_eq!(perfect.mates, largest.mates);
        prop_assert_eq!(perfect.duals, largest.duals);
        prop_assert_eq!(perfect.weight, -largest.weight);
    }

    /// Weights of wildly different sizes hide each other in `f64` sums, and the outcome
    /// still has to be perfect exactly when the graph allows it.
    #[test]
    fn float_outcomes_are_exact_however_the_weights_round(
        (nodes, ends) in even_ends(),
        exponents in vec(-300_i32..300, MAX_EDGES),
    ) {
        let graph = graph(nodes, &ends);
        let weights: Vec<f64> = (0..ends.len()).map(|position| 2.0_f64.powi(exponents[position]) * 1.1).collect();

        let matching = optimal(&graph, &weights);

        let instance = WeightedInstance::new(&graph, &weights).unwrap();
        prop_assert_eq!(2 * matching.edges.len(), nodes as usize);
        prop_assert_eq!(instance.recompute_cost(&matching.edges), Ok(matching.weight));
    }
}

/// The nodes in `pairs` adjacent pairs, joined at random, so that a perfect matching exists
/// and odd cycles abound.
fn large_graph(pairs: u32, salt: u64) -> (Graph, Vec<i64>) {
    let nodes = 2 * pairs;
    let mut state = salt;
    let mut draw = |limit: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % limit
    };
    let mut ends: Vec<(u32, u32)> = (0..pairs).map(|pair| (2 * pair, 2 * pair + 1)).collect();
    for _ in 0..4 * nodes {
        ends.push((draw(u64::from(nodes)) as u32, draw(u64::from(nodes)) as u32));
    }
    let weights = ends.iter().map(|_| draw(1000) as i64 - 500).collect();
    (graph(nodes, &ends), weights)
}

#[test]
fn large_random_graphs_pass_the_checker_and_close_blossoms() {
    let mut blossoms = 0;
    for salt in 0..8 {
        let (graph, weights) = large_graph(150, salt);

        let matching = certified(&graph, &weights);

        assert_eq!(matching.edges.len(), 150);
        blossoms += matching.duals.blossoms.len();
    }
    assert!(blossoms > 0, "the graphs must exercise the blossom");
}
