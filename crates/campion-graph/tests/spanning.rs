//! The public behaviour of minimum spanning forests, their checker and their
//! oracle.

use campion_core::{CheckError, Cost, Solution, SolutionChecker};
use campion_graph::brute_force::{self, BruteForceError, MAX_EDGES};
use campion_graph::generators::{complete, path};
use campion_graph::spanning::{Forest, ForestError, Instance, Violation, minimum_spanning_forest};
use campion_graph::{EdgeId, Graph};
use campion_testkit::{lowest_accepted_cost, property_config, shuffled};
use proptest::collection::vec;
use proptest::prelude::*;

/// The highest finite `i64` cost.
const TOP: i64 = i64::MAX - 1;
const ABSENT: i64 = <i64 as Cost>::INFINITY;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn graph(nodes: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn forest<C>(ids: &[u32], weight: C) -> Forest<C> {
    Forest {
        edges: edges(ids),
        weight,
    }
}

fn parallel_edges(count: usize) -> Graph {
    graph(2, &vec![(0, 1); count])
}

/// Edge ids 0, 1 and 2 form a triangle and edge 3 hangs off it. Its minimum
/// forest is edges 0, 1 and 3, with weight 4.
fn kite() -> (Graph, [i64; 4]) {
    (graph(4, &[(0, 1), (1, 2), (2, 0), (2, 3)]), [1, 2, 3, 1])
}

fn violation_of(graph: &Graph, weights: &[i64], claim: &[u32]) -> Violation {
    let instance = Instance::new(graph, weights).unwrap();
    instance.recompute_cost(&edges(claim)).unwrap_err()
}

// Forests.

#[test]
fn a_disconnected_graph_gets_a_tree_per_component() {
    let graph = graph(6, &[(0, 1), (1, 2), (2, 0), (3, 4)]);

    assert_eq!(
        minimum_spanning_forest(&graph, &[4, 1, 2, 7]),
        Ok(forest(&[1, 2, 3], 10))
    );
    assert_eq!(
        minimum_spanning_forest(&graph, &[4.0, 1.5, 2.0, -7.25]),
        Ok(forest(&[1, 2, 3], -3.75))
    );
}

#[test]
fn ties_go_to_the_lower_edge_id() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);

    assert_eq!(minimum_spanning_forest(&triangle, &[5, 5, 5]), Ok(forest(&[0, 1], 10)));
    assert_eq!(minimum_spanning_forest(&triangle, &[6, 5, 5]), Ok(forest(&[1, 2], 10)));
}

#[test]
fn the_cheapest_of_parallel_edges_wins() {
    assert_eq!(
        minimum_spanning_forest(&parallel_edges(3), &[4, 2, 3]),
        Ok(forest(&[1], 2))
    );
}

#[test]
fn a_self_loop_is_inert() {
    let graph = graph(2, &[(0, 0), (0, 1), (1, 1)]);

    assert_eq!(minimum_spanning_forest(&graph, &[-9, 3, -9]), Ok(forest(&[1], 3)));
}

#[test]
fn an_infinite_edge_is_absent() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    assert_eq!(
        minimum_spanning_forest(&triangle, &[ABSENT, 8, 9]),
        Ok(forest(&[1, 2], 17))
    );
    assert_eq!(
        minimum_spanning_forest(&triangle, &[f64::INFINITY, 8.0, 9.0]),
        Ok(forest(&[1, 2], 17.0))
    );

    // Without its only link, a path falls into two components.
    let path = graph(3, &[(0, 1), (1, 2)]);
    assert_eq!(minimum_spanning_forest(&path, &[1, ABSENT]), Ok(forest(&[0], 1)));
    assert_eq!(
        minimum_spanning_forest(&path, &[1.0, f64::INFINITY]),
        Ok(forest(&[0], 1.0))
    );
}

#[test]
fn invalid_weights_are_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    for invalid in [f64::NAN, f64::NEG_INFINITY] {
        assert_eq!(
            minimum_spanning_forest(&path, &[1.0, invalid]),
            Err(ForestError::InvalidWeight { edge: EdgeId::new(1) })
        );
    }
}

#[test]
fn a_wrong_number_of_weights_is_refused() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let refusal = |weights| ForestError::WeightCount { edges: 2, weights };

    assert_eq!(minimum_spanning_forest(&path, &[1]), Err(refusal(1)));
    assert_eq!(minimum_spanning_forest(&path, &[1, 2, 3]), Err(refusal(3)));
}

#[test]
fn a_graph_without_edges_has_an_empty_forest() {
    assert_eq!(minimum_spanning_forest::<i64>(&graph(0, &[]), &[]), Ok(forest(&[], 0)));
    assert_eq!(
        minimum_spanning_forest::<f64>(&graph(3, &[]), &[]),
        Ok(forest(&[], 0.0))
    );
}

// Totals.

#[test]
fn a_total_above_the_range_overflows() {
    let two_edges = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(minimum_spanning_forest(&two_edges, &[TOP, 0]), Ok(forest(&[0, 1], TOP)));
    assert_eq!(
        minimum_spanning_forest(&two_edges, &[TOP, 1]),
        Err(ForestError::Overflow)
    );
    assert_eq!(
        minimum_spanning_forest(&two_edges, &[f64::MAX, f64::MAX]),
        Err(ForestError::Overflow)
    );
}

#[test]
fn a_total_below_the_range_overflows_instead_of_stopping_at_the_lowest_cost() {
    let one_edge = graph(2, &[(0, 1)]);
    let two_edges = graph(3, &[(0, 1), (1, 2)]);
    let lowest = i64::MIN + 2;

    assert_eq!(minimum_spanning_forest(&one_edge, &[lowest]), Ok(forest(&[0], lowest)));
    assert_eq!(
        minimum_spanning_forest(&one_edge, &[lowest - 1]),
        Err(ForestError::Overflow)
    );
    assert_eq!(
        minimum_spanning_forest(&one_edge, &[i64::MIN]),
        Err(ForestError::Overflow)
    );
    assert_eq!(
        minimum_spanning_forest(&two_edges, &[lowest, -1]),
        Err(ForestError::Overflow)
    );
    assert_eq!(
        minimum_spanning_forest(&two_edges, &[f64::MIN, f64::MIN]),
        Err(ForestError::Overflow)
    );
}

#[test]
fn opposite_extremes_cancel() {
    let two_edges = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        minimum_spanning_forest(&two_edges, &[-TOP, TOP]),
        Ok(forest(&[0, 1], 0))
    );
    assert_eq!(
        minimum_spanning_forest(&two_edges, &[f64::MIN, f64::MAX]),
        Ok(forest(&[0, 1], 0.0))
    );
}

#[test]
fn heavy_edges_outside_the_forest_change_nothing() {
    let weights = [TOP, TOP, 1];

    assert_eq!(
        minimum_spanning_forest(&parallel_edges(3), &weights),
        Ok(forest(&[2], 1))
    );
    // The oracle sums many sets, so it checks all candidates on entry.
    assert_eq!(
        brute_force::minimum_spanning_forest(&parallel_edges(3), &weights),
        Err(BruteForceError::Invalid(ForestError::Overflow))
    );
}

// The checker.

#[test]
fn the_checker_rejects_a_non_forest() {
    let (kite, weights) = kite();

    assert_eq!(
        violation_of(&kite, &weights, &[0, 1, 2, 3]),
        Violation::Cycle { edge: EdgeId::new(2) }
    );
    assert_eq!(
        violation_of(&kite, &weights, &[0, 0, 1, 3]),
        Violation::Cycle { edge: EdgeId::new(0) }
    );
    assert_eq!(
        violation_of(&graph(1, &[(0, 0)]), &[0], &[0]),
        Violation::Cycle { edge: EdgeId::new(0) }
    );
}

#[test]
fn the_checker_rejects_an_edge_that_is_not_available() {
    let (kite, weights) = kite();
    assert_eq!(
        violation_of(&kite, &weights, &[0, 1, 4]),
        Violation::UnknownEdge { edge: EdgeId::new(4) }
    );

    let absent = [1, 2, ABSENT, 1];
    assert_eq!(
        violation_of(&kite, &absent, &[0, 2, 3]),
        Violation::InfiniteEdge { edge: EdgeId::new(2) }
    );
}

#[test]
fn the_checker_rejects_a_forest_that_does_not_span() {
    let (kite, weights) = kite();

    assert_eq!(
        violation_of(&kite, &weights, &[0, 1]),
        Violation::NotSpanning { edge: EdgeId::new(3) }
    );
}

#[test]
fn the_checker_rejects_a_heavier_forest() {
    let (kite, weights) = kite();

    assert_eq!(
        violation_of(&kite, &weights, &[0, 2, 3]),
        Violation::NotMinimum { edge: EdgeId::new(1) }
    );
}

#[test]
fn the_checker_rejects_a_wrong_cost() {
    let (kite, weights) = kite();
    let instance = Instance::new(&kite, &weights).unwrap();

    let claimed = Solution::new(edges(&[0, 1, 3]), 5).unwrap();

    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 5,
            recomputed: 4
        })
    );
}

#[test]
fn the_checker_rejects_a_total_that_overflows() {
    let two_edges = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(violation_of(&two_edges, &[TOP, TOP], &[0, 1]), Violation::Overflow);
}

#[test]
fn the_checker_accepts_a_tied_forest_that_kruskal_would_not_return() {
    let weights = [5, 5];
    let parallel = parallel_edges(2);
    let instance = Instance::new(&parallel, &weights).unwrap();

    assert_eq!(minimum_spanning_forest(&parallel, &weights), Ok(forest(&[0], 5)));
    assert_eq!(instance.recompute_cost(&edges(&[1])), Ok(5));
}

#[test]
fn the_checker_leaves_infinite_edges_unspanned() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let weights = [1, ABSENT];

    let instance = Instance::new(&path, &weights).unwrap();

    assert_eq!(instance.recompute_cost(&edges(&[0])), Ok(1));
}

/// These weights sum to different `f64` values in different orders, so a claim
/// passes only because the checker sums in id order.
#[test]
fn the_order_of_a_claim_does_not_change_its_cost() {
    let path = path(4).unwrap();
    let weights = [0.1, 0.7, 0.2];
    let forest = minimum_spanning_forest(&path, &weights).unwrap();
    let instance = Instance::new(&path, &weights).unwrap();
    assert_ne!(0.7 + 0.2 + 0.1, forest.weight);

    for claim in [[0, 1, 2], [1, 2, 0], [2, 1, 0]] {
        let claimed = Solution::new(edges(&claim), forest.weight).unwrap();
        assert_eq!(instance.check(&claimed), Ok(()));
    }
}

// The oracle.

#[test]
fn the_oracle_agrees_on_a_long_path() {
    let path = path(9).unwrap();
    let weights = [3, -1, 0, 2, 2, -5, 1, 4];

    let forest = brute_force::minimum_spanning_forest(&path, &weights).unwrap();

    assert_eq!(forest, minimum_spanning_forest(&path, &weights).unwrap());
    assert_eq!(forest.edges.len(), 8);
}

#[test]
fn the_oracle_agrees_when_every_weight_is_equal() {
    let complete = complete(6).unwrap();
    let weights = [2; 15];

    let forest = brute_force::minimum_spanning_forest(&complete, &weights).unwrap();

    assert_eq!(forest, minimum_spanning_forest(&complete, &weights).unwrap());
}

#[test]
fn the_oracle_refuses_more_candidates_than_its_limit() {
    let at_limit = brute_force::minimum_spanning_forest(&parallel_edges(MAX_EDGES), &[1; MAX_EDGES]);
    assert_eq!(at_limit, Ok(forest(&[0], 1)));

    let above_limit = parallel_edges(MAX_EDGES + 1);
    assert_eq!(
        brute_force::minimum_spanning_forest(&above_limit, &[1; MAX_EDGES + 1]),
        Err(BruteForceError::TooManyEdges { edges: MAX_EDGES + 1 })
    );

    let mut one_absent = [1; MAX_EDGES + 1];
    one_absent[0] = ABSENT;
    assert_eq!(
        brute_force::minimum_spanning_forest(&above_limit, &one_absent),
        Ok(forest(&[1], 1))
    );

    let mut with_self_loop = vec![(0, 1); MAX_EDGES];
    with_self_loop.push((1, 1));
    assert_eq!(
        brute_force::minimum_spanning_forest(&graph(2, &with_self_loop), &[1; MAX_EDGES + 1]),
        Ok(forest(&[0], 1))
    );
}

#[test]
fn the_oracle_passes_on_invalid_weights() {
    assert_eq!(
        brute_force::minimum_spanning_forest(&parallel_edges(1), &[f64::NAN]),
        Err(BruteForceError::Invalid(ForestError::InvalidWeight {
            edge: EdgeId::new(0)
        }))
    );
}

#[test]
fn the_oracle_never_returns_an_infinite_total() {
    // Summing the large weights first absorbs the small ones, while the sorted
    // order the oracle searches in overflows.
    let small = 2.0_f64.powi(969);
    let weights = [f64::MAX / 2.0, f64::MAX / 2.0, small, small, small, small];
    let path = graph(7, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6)]);

    assert_eq!(
        minimum_spanning_forest(&path, &weights).map(|forest| forest.weight),
        Ok(f64::MAX)
    );
    assert_eq!(
        brute_force::minimum_spanning_forest(&path, &weights),
        Err(BruteForceError::Invalid(ForestError::Overflow))
    );
}

// Properties.

/// A multigraph with self-loops, parallel edges, isolated nodes, many ties and
/// the occasional infinite edge.
fn weighted_graph(max_nodes: u32, max_edges: usize) -> impl Strategy<Value = (Graph, Vec<i64>)> {
    (1..=max_nodes).prop_flat_map(move |nodes| {
        let weight = prop_oneof![9 => -3..=3_i64, 1 => Just(ABSENT)];
        vec((0..nodes, 0..nodes, weight), 0..=max_edges).prop_map(move |edges| {
            let ends: Vec<(u32, u32)> = edges.iter().map(|&(first, second, _)| (first, second)).collect();
            let weights = edges.iter().map(|&(_, _, weight)| weight).collect();
            (graph(nodes, &ends), weights)
        })
    })
}

fn as_floats(weights: &[i64]) -> Vec<f64> {
    weights
        .iter()
        .map(|&weight| if weight == ABSENT { f64::INFINITY } else { weight as f64 })
        .collect()
}

/// Returns every subset of the graph's edges.
fn subsets(graph: &Graph) -> Vec<Vec<EdgeId>> {
    let edge_count = graph.edge_count();
    (0..1_u32 << edge_count)
        .map(|subset| {
            (0..edge_count)
                .filter(|edge| subset >> edge & 1 == 1)
                .map(EdgeId::new)
                .collect()
        })
        .collect()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn kruskal_matches_the_oracle_repeats_and_passes_the_checker((graph, weights) in weighted_graph(6, 10)) {
        let forest = minimum_spanning_forest(&graph, &weights).unwrap();

        prop_assert_eq!(&forest, &brute_force::minimum_spanning_forest(&graph, &weights).unwrap());
        prop_assert_eq!(&forest, &minimum_spanning_forest(&graph, &weights).unwrap());
        let claimed = Solution::new(forest.edges, forest.weight).unwrap();
        prop_assert_eq!(Instance::new(&graph, &weights).unwrap().check(&claimed), Ok(()));
    }

    /// The sums here are exact, because the weights are small whole numbers. Other
    /// `f64` weights could differ, because the oracle sums in another order.
    #[test]
    fn kruskal_matches_the_oracle_with_floats((graph, weights) in weighted_graph(6, 10)) {
        let weights = as_floats(&weights);

        prop_assert_eq!(
            minimum_spanning_forest(&graph, &weights).unwrap(),
            brute_force::minimum_spanning_forest(&graph, &weights).unwrap()
        );
    }

    /// Here accepted means minimum, so an accepted subset costs exactly the optimum.
    #[test]
    fn the_checker_accepts_only_optimal_subsets((graph, weights) in weighted_graph(5, 8)) {
        let instance = Instance::new(&graph, &weights).unwrap();
        let oracle = brute_force::minimum_spanning_forest(&graph, &weights).unwrap();
        let subsets = subsets(&graph);

        prop_assert_eq!(lowest_accepted_cost(&instance, &subsets), Some(oracle.weight));
        for subset in &subsets {
            if let Ok(cost) = instance.recompute_cost(subset) {
                prop_assert_eq!(cost, oracle.weight);
            }
        }
    }

    #[test]
    fn permuting_the_edges_keeps_the_weight((graph, weights) in weighted_graph(12, 30), salt: u64) {
        let order = shuffled(weights.len(), salt);
        let ends: Vec<(u32, u32)> = order
            .iter()
            .map(|&edge| {
                let [first, second] = graph.edges()[edge];
                (first.index() as u32, second.index() as u32)
            })
            .collect();
        let permuted = self::graph(graph.node_count(), &ends);
        let permuted_weights: Vec<i64> = order.iter().map(|&edge| weights[edge]).collect();

        prop_assert_eq!(
            minimum_spanning_forest(&permuted, &permuted_weights).unwrap().weight,
            minimum_spanning_forest(&graph, &weights).unwrap().weight
        );
    }
}
