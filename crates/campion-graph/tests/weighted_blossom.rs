//! The public behaviour of the weighted blossom.
//!
//! Every solve here goes through [`certified_weight`] or [`certified_largest`], so the
//! checker sees every result. A [`Graph`] sorts each node's arcs by head, so shuffling the
//! edges of a simple graph leaves the search order alone, and [`permuted`] relabels the
//! nodes as well.

use campion_core::{Cost, SolutionChecker};
use campion_graph::assignment::{AssignmentOutcome, dense_minimum_assignment};
use campion_graph::brute_force;
use campion_graph::generators::{RandomBipartite, fill_weights, gnm, random_bipartite};
use campion_graph::matching::{
    Duals, FlatDuals, LargestWeightedMatching, WeightError, WeightedInstance, WeightedMatching,
    WeightedMatchingWorkspace, maximum_bipartite_matching, maximum_cardinality_matching, maximum_weight_matching,
};
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::collection::vec;
use proptest::prelude::*;

const INFINITE: i64 = i64::INFINITY;

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

/// Solves for greatest weight, and confirms the result against the checker.
fn certified_weight(graph: &Graph, weights: &[i64]) -> WeightedMatching<i64> {
    let matching = maximum_weight_matching(graph, weights).unwrap();
    let instance = WeightedInstance::new(graph, weights).unwrap();
    assert_eq!(instance.check_maximum_weight(&matching.edges, &matching.duals), Ok(()));
    assert_eq!(instance.recompute_cost(&matching.edges), Ok(matching.weight));
    confirm_mates(graph, &matching);
    matching
}

/// Solves for the heaviest of the largest, and confirms the result against the checker.
fn certified_largest(graph: &Graph, weights: &[i64]) -> LargestWeightedMatching<i64> {
    let largest = maximum_cardinality_matching(graph, weights).unwrap();
    let matching = &largest.matching;
    let instance = WeightedInstance::new(graph, weights).unwrap();
    assert_eq!(
        instance.check_maximum_cardinality(&matching.edges, &matching.duals, &largest.barrier),
        Ok(())
    );
    assert_eq!(instance.recompute_cost(&matching.edges), Ok(matching.weight));
    confirm_mates(graph, matching);
    largest
}

/// Confirms that `mates` and `edges` say the same thing.
fn confirm_mates<C>(graph: &Graph, matching: &WeightedMatching<C>) {
    assert_eq!(matching.mates.len(), graph.node_count() as usize);
    let mut from_mates: Vec<EdgeId> = matching.mates.iter().flatten().map(|arc| arc.edge()).collect();
    from_mates.sort_unstable();
    from_mates.dedup();
    assert_eq!(from_mates, matching.edges);
    for (node, arc) in matching.mates.iter().enumerate() {
        if let Some(arc) = arc {
            assert_eq!(graph.head(arc.rev()), NodeId::new(node as u32));
            assert_eq!(matching.mates[graph.head(*arc).index()], Some(arc.rev()));
        }
    }
}

/// Returns `graph` with its edges shuffled and its nodes relabelled, with `weights`
/// following their edges.
fn permuted<C: Copy>(graph: &Graph, weights: &[C], salt: u64) -> (Graph, Vec<C>) {
    let new_ids = shuffled(graph.node_count() as usize, salt);
    let order = shuffled(graph.edge_count() as usize, scrambled(salt, 0));
    let new_end = |node: NodeId| new_ids[node.index()] as u32;
    let ends: Vec<(u32, u32)> = order
        .iter()
        .map(|&edge| {
            let [first, second] = graph.edges()[edge];
            (new_end(first), new_end(second))
        })
        .collect();
    let new_weights = order.iter().map(|&edge| weights[edge]).collect();
    (self::graph(graph.node_count(), &ends), new_weights)
}

/// A shape from NetworkX, with its optima. Each optimum is the only one in its mode, and
/// nodes number from one, as the source does, so node 0 stays free.
struct NamedCase {
    name: &'static str,
    edges: &'static [(u32, u32, i64)],
    matching: &'static [(u32, u32)],
    weight: i64,
    largest: &'static [(u32, u32)],
    largest_weight: i64,
}

impl NamedCase {
    /// The same optimum in both modes.
    const fn same_in_both(
        name: &'static str,
        edges: &'static [(u32, u32, i64)],
        matching: &'static [(u32, u32)],
        weight: i64,
    ) -> Self {
        Self {
            name,
            edges,
            matching,
            weight,
            largest: matching,
            largest_weight: weight,
        }
    }

    fn graph_and_weights(&self) -> (Graph, Vec<i64>) {
        let nodes = self.edges.iter().map(|&(first, second, _)| first.max(second) + 1).max();
        let ends: Vec<(u32, u32)> = self.edges.iter().map(|&(first, second, _)| (first, second)).collect();
        let weights = self.edges.iter().map(|&(_, _, weight)| weight).collect();
        (graph(nodes.unwrap_or(0), &ends), weights)
    }
}

/// The ends of `edges`, each pair in ascending order, and the pairs sorted.
fn pairs(graph: &Graph, edges: &[EdgeId]) -> Vec<(u32, u32)> {
    let mut pairs: Vec<(u32, u32)> = edges
        .iter()
        .map(|&edge| {
            let [first, second] = graph.ends(edge).map(|node| node.index() as u32);
            (first.min(second), first.max(second))
        })
        .collect();
    pairs.sort_unstable();
    pairs
}

/// The shared base of the nasty blossoms.
macro_rules! nasty_edges {
    ($four_eight:literal, $five_seven:literal) => {
        &[
            (1, 2, 45),
            (1, 5, 45),
            (2, 3, 50),
            (3, 4, 45),
            (4, 5, 50),
            (1, 6, 30),
            (3, 9, 35),
            (4, 8, $four_eight),
            (5, 7, $five_seven),
            (9, 10, 5),
        ]
    };
}

/// The cases of `networkx/algorithms/tests/test_matching.py`, class
/// `TestMaxWeightMatching`, on the `main` branch of NetworkX (BSD-3-Clause), which took
/// them from Joris van Rantwijk's test suite.
const NAMED_CASES: &[NamedCase] = &[
    NamedCase::same_in_both("test_single_edge", &[(0, 1, 1)], &[(0, 1)], 1),
    NamedCase::same_in_both("test_two_path", &[(1, 2, 10), (2, 3, 11)], &[(2, 3)], 11),
    NamedCase {
        name: "test_path",
        edges: &[(1, 2, 5), (2, 3, 11), (3, 4, 5)],
        matching: &[(2, 3)],
        weight: 11,
        largest: &[(1, 2), (3, 4)],
        largest_weight: 10,
    },
    NamedCase::same_in_both(
        "test_square",
        &[(1, 4, 2), (2, 3, 2), (1, 2, 1), (3, 4, 4)],
        &[(1, 2), (3, 4)],
        5,
    ),
    NamedCase {
        name: "test_negative_weights",
        edges: &[(1, 2, 2), (1, 3, -2), (2, 3, 1), (2, 4, -1), (3, 4, -6)],
        matching: &[(1, 2)],
        weight: 2,
        largest: &[(1, 3), (2, 4)],
        largest_weight: -3,
    },
    NamedCase::same_in_both(
        "test_s_blossom",
        &[(1, 2, 8), (1, 3, 9), (2, 3, 10), (3, 4, 7)],
        &[(1, 2), (3, 4)],
        15,
    ),
    NamedCase::same_in_both(
        "test_s_blossom, extended",
        &[(1, 2, 8), (1, 3, 9), (2, 3, 10), (3, 4, 7), (1, 6, 5), (4, 5, 6)],
        &[(1, 6), (2, 3), (4, 5)],
        21,
    ),
    NamedCase::same_in_both(
        "test_s_t_blossom",
        &[(1, 2, 9), (1, 3, 8), (2, 3, 10), (1, 4, 5), (4, 5, 4), (1, 6, 3)],
        &[(1, 6), (2, 3), (4, 5)],
        17,
    ),
    NamedCase::same_in_both(
        "test_s_t_blossom, second",
        &[(1, 2, 9), (1, 3, 8), (2, 3, 10), (1, 4, 5), (4, 5, 3), (1, 6, 4)],
        &[(1, 6), (2, 3), (4, 5)],
        17,
    ),
    NamedCase::same_in_both(
        "test_s_t_blossom, third",
        &[(1, 2, 9), (1, 3, 8), (2, 3, 10), (1, 4, 5), (4, 5, 3), (3, 6, 4)],
        &[(1, 2), (3, 6), (4, 5)],
        16,
    ),
    NamedCase::same_in_both(
        "test_nested_s_blossom",
        &[
            (1, 2, 9),
            (1, 3, 9),
            (2, 3, 10),
            (2, 4, 8),
            (3, 5, 8),
            (4, 5, 10),
            (5, 6, 6),
        ],
        &[(1, 3), (2, 4), (5, 6)],
        23,
    ),
    NamedCase::same_in_both(
        "test_nested_s_blossom_relabel",
        &[
            (1, 2, 10),
            (1, 7, 10),
            (2, 3, 12),
            (3, 4, 20),
            (3, 5, 20),
            (4, 5, 25),
            (5, 6, 10),
            (6, 7, 10),
            (7, 8, 8),
        ],
        &[(1, 2), (3, 4), (5, 6), (7, 8)],
        48,
    ),
    NamedCase::same_in_both(
        "test_nested_s_blossom_expand",
        &[
            (1, 2, 8),
            (1, 3, 8),
            (2, 3, 10),
            (2, 4, 12),
            (3, 5, 12),
            (4, 5, 14),
            (4, 6, 12),
            (5, 7, 12),
            (6, 7, 14),
            (7, 8, 12),
        ],
        &[(1, 2), (3, 5), (4, 6), (7, 8)],
        44,
    ),
    NamedCase::same_in_both(
        "test_s_blossom_relabel_expand",
        &[
            (1, 2, 23),
            (1, 5, 22),
            (1, 6, 15),
            (2, 3, 25),
            (3, 4, 22),
            (4, 5, 25),
            (4, 8, 14),
            (5, 7, 13),
        ],
        &[(1, 6), (2, 3), (4, 8), (5, 7)],
        67,
    ),
    NamedCase::same_in_both(
        "test_nested_s_blossom_relabel_expand",
        &[
            (1, 2, 19),
            (1, 3, 20),
            (1, 8, 8),
            (2, 3, 25),
            (2, 4, 18),
            (3, 5, 18),
            (4, 5, 13),
            (4, 7, 7),
            (5, 6, 7),
        ],
        &[(1, 8), (2, 3), (4, 7), (5, 6)],
        47,
    ),
    NamedCase::same_in_both(
        "test_nasty_blossom1",
        nasty_edges!(35, 26),
        &[(1, 6), (2, 3), (4, 8), (5, 7), (9, 10)],
        146,
    ),
    NamedCase::same_in_both(
        "test_nasty_blossom2",
        nasty_edges!(26, 40),
        &[(1, 6), (2, 3), (4, 8), (5, 7), (9, 10)],
        151,
    ),
    NamedCase::same_in_both(
        "test_nasty_blossom_least_slack",
        nasty_edges!(28, 26),
        &[(1, 6), (2, 3), (4, 8), (5, 7), (9, 10)],
        139,
    ),
    NamedCase::same_in_both(
        "test_nasty_blossom_augmenting",
        &[
            (1, 2, 45),
            (1, 7, 45),
            (2, 3, 50),
            (3, 4, 45),
            (4, 5, 95),
            (4, 6, 94),
            (5, 6, 94),
            (6, 7, 50),
            (1, 8, 30),
            (3, 11, 35),
            (5, 9, 36),
            (7, 10, 26),
            (11, 12, 5),
        ],
        &[(1, 8), (2, 3), (4, 6), (5, 9), (7, 10), (11, 12)],
        241,
    ),
    NamedCase::same_in_both(
        "test_nasty_blossom_expand_recursively",
        &[
            (1, 2, 40),
            (1, 3, 40),
            (2, 3, 60),
            (2, 4, 55),
            (3, 5, 55),
            (4, 5, 50),
            (1, 8, 15),
            (5, 7, 30),
            (7, 6, 10),
            (8, 10, 10),
            (4, 9, 30),
        ],
        &[(1, 2), (3, 5), (4, 9), (6, 7), (8, 10)],
        145,
    ),
];

#[test]
fn named_cases_reach_their_optima() {
    for case in NAMED_CASES {
        let (graph, weights) = case.graph_and_weights();

        let matching = certified_weight(&graph, &weights);
        assert_eq!(pairs(&graph, &matching.edges), case.matching, "{}", case.name);
        assert_eq!(matching.weight, case.weight, "{}", case.name);

        let largest = certified_largest(&graph, &weights).matching;
        assert_eq!(pairs(&graph, &largest.edges), case.largest, "{}", case.name);
        assert_eq!(largest.weight, case.largest_weight, "{}", case.name);
    }
}

#[test]
fn named_cases_keep_their_weight_under_permutation() {
    for case in NAMED_CASES {
        let (graph, weights) = case.graph_and_weights();
        for salt in 0..16 {
            let (graph, weights) = permuted(&graph, &weights, salt);
            assert_eq!(certified_weight(&graph, &weights).weight, case.weight, "{}", case.name);
            let largest = certified_largest(&graph, &weights).matching;
            assert_eq!(largest.weight, case.largest_weight, "{}", case.name);
        }
    }
}

/// The hard shapes must really reach the blossom code. This fails if a solve stops short.
#[test]
fn named_cases_close_blossoms() {
    let mut workspace = WeightedMatchingWorkspace::new();
    for name in [
        "test_s_blossom, extended",
        "test_nested_s_blossom_expand",
        "test_nasty_blossom1",
    ] {
        let case = NAMED_CASES.iter().find(|case| case.name == name).unwrap();
        let (graph, weights) = case.graph_and_weights();
        workspace.maximum_weight(&graph, &weights).unwrap();
        assert!(workspace.blossoms() > 0, "{name}");
        assert!(workspace.stages() > 1, "{name}");
    }
}

#[test]
fn a_self_loop_is_never_matched() {
    let loop_only = graph(1, &[(0, 0)]);
    assert!(certified_weight(&loop_only, &[100]).edges.is_empty());
    assert!(certified_largest(&loop_only, &[100]).matching.edges.is_empty());
}

#[test]
fn float_weights_reach_the_named_optimum() {
    let path = graph(5, &[(1, 2), (2, 3), (1, 3), (1, 4)]);
    let weights = [std::f64::consts::PI, std::f64::consts::E, 3.0, 2.0_f64.sqrt()];

    let matching = maximum_weight_matching(&path, &weights).unwrap();
    assert_eq!(pairs(&path, &matching.edges), [(1, 4), (2, 3)]);

    let largest = maximum_cardinality_matching(&path, &weights).unwrap().matching;
    assert_eq!(pairs(&path, &largest.edges), [(1, 4), (2, 3)]);
}

/// Picks weights of one of several kinds, so a case can be negative, constant or have
/// absent edges.
fn generated_weights(count: usize, salt: u64) -> Vec<i64> {
    let number = |index: usize| scrambled(salt, index + 1);
    let kind = scrambled(salt, 0) % 6;
    let constant = [7, 0, -7][(scrambled(salt, 0) / 8 % 3) as usize];
    (0..count)
        .map(|index| match kind {
            0 | 1 => number(index) as i64 % 11,
            2 => (number(index) % 2) as i64,
            3 => constant,
            4 if number(index) % 5 == 0 => INFINITE,
            4 => number(index) as i64 % 11,
            _ => -((number(index) % 11) as i64),
        })
        .collect()
}

fn ends_strategy() -> impl Strategy<Value = (u32, Vec<(u32, u32)>)> {
    (1..=9_u32).prop_flat_map(|nodes| {
        let ends = vec((0..nodes, 0..nodes), 0..=20);
        (Just(nodes), ends)
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn maximum_weight_agrees_with_brute_force((nodes, ends) in ends_strategy(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights = generated_weights(ends.len(), salt);

        let found = certified_weight(&graph, &weights);

        let oracle = brute_force::maximum_weight_matching(&graph, &weights).unwrap();
        prop_assert_eq!(found.weight, oracle.weight);
    }

    #[test]
    fn maximum_cardinality_agrees_with_brute_force((nodes, ends) in ends_strategy(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights = generated_weights(ends.len(), salt);

        let found = certified_largest(&graph, &weights).matching;

        let oracle = brute_force::maximum_cardinality_matching(&graph, &weights).unwrap();
        prop_assert_eq!(found.edges.len(), oracle.edges.len());
        prop_assert_eq!(found.weight, oracle.weight);
    }

    #[test]
    fn permuting_edges_keeps_the_weight((nodes, ends) in ends_strategy(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights = generated_weights(ends.len(), salt);
        let (permuted, new_weights) = permuted(&graph, &weights, salt);

        prop_assert_eq!(
            certified_weight(&graph, &weights).weight,
            certified_weight(&permuted, &new_weights).weight
        );
        prop_assert_eq!(
            certified_largest(&graph, &weights).matching.weight,
            certified_largest(&permuted, &new_weights).matching.weight
        );
    }

    #[test]
    fn the_largest_accepted_weights_agree_with_brute_force((nodes, ends) in ends_strategy(), salt in any::<u64>()) {
        let limit = i64::MAX / i64::from((16 * nodes).next_power_of_two());
        let graph = graph(nodes, &ends);
        let weights: Vec<i64> = (0..ends.len())
            .map(|index| [limit, limit - 1, -limit, 1 - limit, 0][(scrambled(salt, index) % 5) as usize])
            .collect();

        prop_assert_eq!(
            certified_weight(&graph, &weights).weight,
            brute_force::maximum_weight_matching(&graph, &weights).unwrap().weight
        );
        prop_assert_eq!(
            certified_largest(&graph, &weights).matching.weight,
            brute_force::maximum_cardinality_matching(&graph, &weights).unwrap().weight
        );
    }

    #[test]
    fn a_repeated_solve_gives_the_same_result((nodes, ends) in ends_strategy(), salt in any::<u64>()) {
        let graph = graph(nodes, &ends);
        let weights = generated_weights(ends.len(), salt);

        prop_assert_eq!(certified_weight(&graph, &weights), certified_weight(&graph, &weights));
        prop_assert_eq!(certified_largest(&graph, &weights), certified_largest(&graph, &weights));
    }
}

#[test]
fn large_random_graphs_pass_the_checker() {
    for seed in 0..3 {
        let graph = gnm(1000, 10_000, seed).unwrap();
        let mut wide = vec![0; 10_000];
        fill_weights(&mut wide, -1_000_000..=1_000_000, seed).unwrap();
        let mut positive = vec![0; 10_000];
        fill_weights(&mut positive, 1..=1_000_000, seed).unwrap();
        let constant = vec![7; 10_000];

        for weights in [&wide, &positive, &constant] {
            let matching = certified_weight(&graph, weights);
            let largest = certified_largest(&graph, weights).matching;
            assert!(largest.edges.len() >= matching.edges.len());
            assert!(largest.weight <= matching.weight);
        }
    }
}

/// The dense cost matrix of a reduction to assignment: rows are the left nodes, columns
/// the right nodes and then one dummy per left node. A dummy costs `dummy_cost` and only
/// its own row can use it.
fn assignment_costs(RandomBipartite { graph, sides }: &RandomBipartite, weights: &[i64], dummy_cost: i64) -> Reduction {
    let left: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !sides.is_right(node))
        .collect();
    let right: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| sides.is_right(node))
        .collect();
    let column_of = |node: NodeId| right.iter().position(|&candidate| candidate == node).unwrap();
    let columns = right.len() + left.len();
    let mut costs = vec![i64::INFINITY; left.len() * columns];
    for (row, &node) in left.iter().enumerate() {
        costs[row * columns + right.len() + row] = dummy_cost;
        for &arc in graph.arcs(node) {
            let cost = &mut costs[row * columns + column_of(graph.head(arc))];
            *cost = (*cost).min(-weights[arc.edge().index()]);
        }
    }
    Reduction {
        rows: left.len() as u32,
        columns: columns as u32,
        costs,
    }
}

struct Reduction {
    rows: u32,
    columns: u32,
    costs: Vec<i64>,
}

impl Reduction {
    fn cost(&self) -> i64 {
        let outcome = dense_minimum_assignment(self.rows, self.columns, &self.costs).unwrap();
        let AssignmentOutcome::Optimal(found) = outcome else {
            panic!("the dummies keep every row feasible");
        };
        found.cost
    }
}

#[test]
fn bipartite_weights_equal_the_assignment_solver() {
    for seed in 0..40 {
        let left = 2 + (seed as u32 % 7) * 5;
        let right = 3 + (seed as u32 % 5) * 6;
        let bipartite = random_bipartite(left, right, left * right / 2, seed).unwrap();
        let mut weights = vec![0; bipartite.graph.edge_count() as usize];
        fill_weights(&mut weights, -100..=100, seed).unwrap();

        let found = certified_weight(&bipartite.graph, &weights);
        assert_eq!(found.weight, -assignment_costs(&bipartite, &weights, 0).cost());

        let large_dummy = 2 * weights.iter().map(|weight| weight.abs()).sum::<i64>() + 1;
        let size = maximum_bipartite_matching(&bipartite.graph, &bipartite.sides)
            .unwrap()
            .edges
            .len();
        let unmatched = i64::from(left) - size as i64;
        let cost = assignment_costs(&bipartite, &weights, large_dummy).cost();
        let largest = certified_largest(&bipartite.graph, &weights).matching;
        assert_eq!(largest.edges.len(), size);
        assert_eq!(largest.weight, large_dummy * unmatched - cost);
    }
}

fn assert_refused_in_both_modes<C: campion_core::HalvableCost>(graph: &Graph, weights: &[C]) {
    assert_eq!(
        maximum_weight_matching(graph, weights).err(),
        Some(WeightError::Overflow)
    );
    assert_eq!(
        maximum_cardinality_matching(graph, weights).err(),
        Some(WeightError::Overflow)
    );
}

#[test]
fn the_range_limit_for_two_nodes_is_two_to_the_58() {
    let pair = graph(2, &[(0, 1)]);
    for limit in [(1_i64 << 58) - 1, -((1_i64 << 58) - 1)] {
        certified_weight(&pair, &[limit]);
        certified_largest(&pair, &[limit]);
    }
    assert_refused_in_both_modes(&pair, &[1_i64 << 58]);
    assert_refused_in_both_modes(&pair, &[-(1_i64 << 58)]);
}

#[test]
fn the_range_limit_for_three_nodes_is_two_to_the_57() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);
    for limit in [(1_i64 << 57) - 1, -((1_i64 << 57) - 1)] {
        certified_weight(&triangle, &[limit; 3]);
        certified_largest(&triangle, &[limit; 3]);
    }
    assert_refused_in_both_modes(&triangle, &[1_i64 << 57, 1, 1]);
    assert_refused_in_both_modes(&triangle, &[1, -(1_i64 << 57), 1]);
}

#[test]
fn weights_with_no_finite_magnitude_are_refused() {
    let pair = graph(2, &[(0, 1)]);
    assert_refused_in_both_modes(&pair, &[i64::MIN]);
    assert_refused_in_both_modes(&pair, &[-i64::MAX]);
}

#[test]
fn float_weights_near_the_top_of_the_range_are_refused() {
    assert_refused_in_both_modes(&graph(2, &[(0, 1)]), &[1e308]);
}

#[test]
fn absent_edges_do_not_count_towards_the_range() {
    let with_loop = graph(2, &[(0, 1), (0, 0)]);
    let huge = i64::MAX - 1;
    assert_eq!(certified_weight(&with_loop, &[3, huge]).weight, 3);
    assert_eq!(certified_largest(&with_loop, &[3, i64::MIN]).matching.weight, 3);

    let with_infinite = graph(2, &[(0, 1), (0, 1)]);
    assert_eq!(certified_weight(&with_infinite, &[3, INFINITE]).weight, 3);
    assert_eq!(certified_largest(&with_infinite, &[3, INFINITE]).matching.weight, 3);
}

fn alternating_path(nodes: u32, weight: i64) -> (Graph, Vec<i64>) {
    let ends: Vec<(u32, u32)> = (1..nodes).map(|node| (node - 1, node)).collect();
    let weights = (0..nodes - 1)
        .map(|edge| if edge % 2 == 0 { -weight } else { weight })
        .collect();
    (graph(nodes, &ends), weights)
}

/// The perfect matching must take every negative edge, which drives the duals far past
/// the weights. This is why the range rule has a factor of n.
#[test]
fn maximum_cardinality_duals_grow_with_the_node_count() {
    let weight = 1000;
    let (path, weights) = alternating_path(512, weight);

    let matching = certified_largest(&path, &weights).matching;

    assert_eq!(matching.edges.len(), 256);
    let largest = matching.duals.doubled_nodes.iter().map(|dual| dual.abs()).max();
    assert!(largest.unwrap() > 8 * weight);
}

#[test]
fn the_largest_accepted_weight_survives_the_worst_path() {
    let (path, weights) = alternating_path(512, (1 << 50) - 1);

    assert_eq!(certified_largest(&path, &weights).matching.edges.len(), 256);
    let (path, weights) = alternating_path(512, 1 << 50);
    assert_refused_in_both_modes(&path, &weights);
}

/// Debug builds panic on an overflow, so these solves would show a bound that is too low.
#[test]
fn the_largest_accepted_weights_solve_a_large_random_graph() {
    let limit = (1 << 49) - 1;
    let graph = gnm(1000, 10_000, 0).unwrap();
    let mut weights = vec![0; 10_000];
    fill_weights(&mut weights, -limit..=limit, 1).unwrap();
    weights[0] = limit;

    certified_weight(&graph, &weights);
    certified_largest(&graph, &weights);
}

#[test]
fn invalid_input_is_refused() {
    let pair = graph(2, &[(0, 1)]);
    let with_loop = graph(2, &[(0, 0)]);
    let wrong_count = WeightError::WeightCount { edges: 1, weights: 2 };
    let invalid = WeightError::InvalidWeight { edge: EdgeId::new(0) };

    assert_eq!(maximum_weight_matching(&pair, &[1, 2]).err(), Some(wrong_count));
    assert_eq!(maximum_cardinality_matching(&pair, &[1, 2]).err(), Some(wrong_count));
    for weight in [f64::NAN, f64::NEG_INFINITY] {
        assert_eq!(maximum_weight_matching(&pair, &[weight]).err(), Some(invalid));
        assert_eq!(maximum_cardinality_matching(&with_loop, &[weight]).err(), Some(invalid));
    }
}

#[test]
fn a_graph_with_nothing_to_match_gives_an_empty_result() {
    let cases = [
        (graph(0, &[]), vec![]),
        (graph(1, &[]), vec![]),
        (graph(5, &[]), vec![]),
        (graph(3, &[(0, 1), (1, 2)]), vec![INFINITE, INFINITE]),
    ];
    for (graph, weights) in cases {
        let matching = certified_weight(&graph, &weights);
        assert!(matching.edges.is_empty());
        assert_eq!(matching.weight, 0);
        let largest = certified_largest(&graph, &weights);
        assert!(largest.matching.edges.is_empty());
        assert!(largest.barrier.is_empty());
    }
}

#[test]
fn all_negative_weights_only_tempt_maximum_cardinality() {
    let path = graph(4, &[(0, 1), (1, 2), (2, 3)]);
    let weights = [-1, -1, -1];

    assert!(certified_weight(&path, &weights).edges.is_empty());
    let largest = certified_largest(&path, &weights).matching;
    assert_eq!(largest.edges, edges(&[0, 2]));
    assert_eq!(largest.weight, -2);
}

#[test]
fn zero_weights_are_solved() {
    let triangle = graph(3, &[(0, 1), (1, 2), (2, 0)]);

    assert_eq!(certified_weight(&triangle, &[0, 0, 0]).weight, 0);
    assert_eq!(certified_largest(&triangle, &[0, 0, 0]).matching.edges.len(), 1);
}

#[test]
fn finite_edges_with_no_perfect_matching_leave_a_barrier() {
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);

    let largest = certified_largest(&star, &[1, 2, 3]);

    assert_eq!(largest.matching.edges, edges(&[2]));
    assert_eq!(largest.barrier, [NodeId::new(0)]);
}

/// With the infinite middle edge, the outer edges are a maximum matching only of the
/// finite edges, and a barrier of all the edges would prove nothing.
#[test]
fn a_barrier_counts_finite_edges_alone() {
    let path = graph(4, &[(0, 1), (1, 2), (2, 3)]);
    let weights = [INFINITE, 5, INFINITE];

    let largest = certified_largest(&path, &weights);

    assert_eq!(largest.matching.edges, edges(&[1]));
    assert!(largest.barrier.is_empty());
}

#[test]
fn the_heavier_of_parallel_edges_is_matched() {
    let doubled = graph(2, &[(0, 1), (1, 0), (0, 1)]);
    let weights = [3, 9, 5];

    assert_eq!(certified_weight(&doubled, &weights).edges, edges(&[1]));
    assert_eq!(certified_largest(&doubled, &weights).matching.edges, edges(&[1]));
}

#[test]
fn a_certificate_refuses_a_worse_matching() {
    let path = graph(4, &[(0, 1), (1, 2), (2, 3)]);
    let weights = [1, 10, 1];
    let instance = WeightedInstance::new(&path, &weights).unwrap();

    let heaviest = certified_weight(&path, &weights);
    assert!(instance.check_maximum_weight(&edges(&[0, 2]), &heaviest.duals).is_err());

    let largest = certified_largest(&path, &weights);
    let duals = &largest.matching.duals;
    assert!(
        instance
            .check_maximum_cardinality(&edges(&[1]), duals, &largest.barrier)
            .is_err()
    );
}

#[test]
fn a_workspace_is_empty_before_its_first_solve() {
    let workspace = WeightedMatchingWorkspace::<i64>::new();

    assert!(workspace.mates().is_empty());
    assert!(workspace.edges().is_empty());
    assert!(workspace.barrier().is_empty());
    assert_eq!(workspace.weight(), 0);
    assert_eq!(workspace.stages(), 0);
    assert_eq!(workspace.blossoms(), 0);
    let duals = workspace.duals();
    assert!(duals.doubled_nodes.is_empty());
    assert!(duals.blossoms.is_empty());
}

#[test]
fn a_workspace_gives_what_a_fresh_solve_gives() {
    let large = gnm(60, 240, 1).unwrap();
    let small = gnm(9, 16, 2).unwrap();
    let large_weights = generated_weights(240, 3);
    let small_weights = generated_weights(16, 4);
    let mut workspace = WeightedMatchingWorkspace::new();
    let mut flat = FlatDuals::new();

    for (graph, weights) in [
        (&large, &large_weights),
        (&small, &small_weights),
        (&large, &large_weights),
    ] {
        workspace.maximum_weight(graph, weights).unwrap();
        let fresh = certified_weight(graph, weights);
        assert_eq!(workspace.edges(), fresh.edges);
        assert_eq!(workspace.mates(), fresh.mates);
        assert_eq!(workspace.weight(), fresh.weight);
        assert_eq!(workspace.duals(), fresh.duals);

        workspace.maximum_cardinality(graph, weights).unwrap();
        let fresh = certified_largest(graph, weights);
        assert_eq!(workspace.edges(), fresh.matching.edges);
        assert_eq!(workspace.barrier(), fresh.barrier);
        assert_eq!(workspace.duals(), fresh.matching.duals);

        // Writing into a buffer that held a larger certificate gives the same duals.
        workspace.write_duals(&mut flat);
        assert_eq!(Duals::from(&flat), fresh.matching.duals);
    }
}

#[test]
fn a_refused_input_leaves_the_previous_result() {
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(&star, &[1, 2, 3]).unwrap();

    assert_eq!(
        workspace.maximum_weight(&star, &[1, 2]),
        Err(WeightError::WeightCount { edges: 3, weights: 2 })
    );
    assert_eq!(
        workspace.maximum_cardinality(&star, &[i64::MIN, 0, 0]),
        Err(WeightError::Overflow)
    );

    assert_eq!(workspace.edges(), edges(&[2]));
    assert_eq!(workspace.weight(), 3);
    assert_eq!(workspace.barrier(), [NodeId::new(0)]);
}

#[test]
fn a_maximum_weight_solve_empties_the_barrier() {
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);
    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_cardinality(&star, &[1, 2, 3]).unwrap();
    assert!(!workspace.barrier().is_empty());

    workspace.maximum_weight(&star, &[1, 2, 3]).unwrap();

    assert!(workspace.barrier().is_empty());
}

#[test]
fn integer_valued_floats_agree_with_integers() {
    for seed in 0..20 {
        let graph = gnm(40, 120, seed).unwrap();
        let mut weights = vec![0; 120];
        fill_weights(&mut weights, -1000..=1000, seed).unwrap();
        let floats: Vec<f64> = weights.iter().map(|&weight| weight as f64).collect();
        let instance = WeightedInstance::new(&graph, &floats).unwrap();

        let matching = maximum_weight_matching(&graph, &floats).unwrap();
        assert_eq!(matching.weight, certified_weight(&graph, &weights).weight as f64);
        assert_eq!(instance.check_maximum_weight(&matching.edges, &matching.duals), Ok(()));

        let largest = maximum_cardinality_matching(&graph, &floats).unwrap();
        let exact = certified_largest(&graph, &weights).matching;
        assert_eq!(largest.matching.weight, exact.weight as f64);
        let matching = &largest.matching;
        assert_eq!(
            instance.check_maximum_cardinality(&matching.edges, &matching.duals, &largest.barrier),
            Ok(())
        );
    }
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn fractional_floats_give_a_valid_matching_near_the_optimum(
        (nodes, ends) in ends_strategy(),
        salt in any::<u64>(),
    ) {
        let graph = graph(nodes, &ends);
        let weights: Vec<f64> = (0..ends.len())
            .map(|index| (scrambled(salt, index) % 2_000_001) as f64 / 1e6 - 1.0)
            .collect();
        let instance = WeightedInstance::new(&graph, &weights).unwrap();

        let matching = maximum_weight_matching(&graph, &weights).unwrap();
        let oracle = brute_force::maximum_weight_matching(&graph, &weights).unwrap();
        prop_assert_eq!(instance.recompute_cost(&matching.edges), Ok(matching.weight));
        prop_assert!((matching.weight - oracle.weight).abs() < 1e-9);

        let largest = maximum_cardinality_matching(&graph, &weights).unwrap().matching;
        let oracle = brute_force::maximum_cardinality_matching(&graph, &weights).unwrap();
        prop_assert_eq!(instance.recompute_cost(&largest.edges), Ok(largest.weight));
        prop_assert_eq!(largest.edges.len(), oracle.edges.len());
        prop_assert!((largest.weight - oracle.weight).abs() < 1e-9);
    }
}

/// Node 0 is a free root, and layer k is the pair (2k + 1, 2k + 2), matched at a weight
/// above the edges that join the layers. Each layer closes a blossom round the last.
fn ladder(layers: u32) -> (Vec<(u32, u32)>, Vec<i64>) {
    let heavy = 4 * i64::from(layers) + 10;
    let mut ends = vec![(0, 1), (0, 2)];
    let mut weights = vec![heavy - 1, heavy - 1];
    for layer in 0..layers {
        let (first, second) = (2 * layer + 1, 2 * layer + 2);
        ends.push((first, second));
        weights.push(heavy);
        if layer > 0 {
            ends.extend([(first - 2, first), (second - 2, second)]);
            weights.extend([heavy - 1, heavy - 1]);
        }
    }
    (ends, weights)
}

/// Returns how deep the blossoms of a certificate nest, which is the longest chain of
/// blossoms that hold one node.
fn nesting_depth(matching: &WeightedMatching<i64>) -> usize {
    let mut holders = vec![0; matching.mates.len()];
    for blossom in &matching.duals.blossoms {
        for node in &blossom.nodes {
            holders[node.index()] += 1;
        }
    }
    holders.into_iter().max().unwrap_or(0)
}

const LAYERS: u32 = 1000;

/// A recursive implementation would need a stack as deep as these blossoms nest.
#[test]
fn deep_nesting_stays_on_explicit_stacks() {
    let (ends, weights) = ladder(LAYERS);
    let graph = graph(2 * LAYERS + 1, &ends);

    let matching = certified_weight(&graph, &weights);
    assert_eq!(matching.edges.len(), LAYERS as usize);
    assert!(nesting_depth(&matching) >= LAYERS as usize / 2);

    let largest = certified_largest(&graph, &weights).matching;
    assert_eq!(largest.edges.len(), LAYERS as usize);
    assert!(nesting_depth(&largest) >= LAYERS as usize / 2);
}

/// The pendant node makes a path through the whole nest, so the solve must augment
/// through it and then open it.
#[test]
fn a_path_through_a_deep_nest_is_augmented() {
    let (mut ends, mut weights) = ladder(LAYERS);
    let heavy = 4 * i64::from(LAYERS) + 10;
    ends.push((2 * LAYERS, 2 * LAYERS + 1));
    weights.push(heavy - 1);
    let graph = graph(2 * LAYERS + 2, &ends);

    assert_eq!(certified_weight(&graph, &weights).edges.len(), LAYERS as usize + 1);
    assert_eq!(
        certified_largest(&graph, &weights).matching.edges.len(),
        LAYERS as usize + 1
    );

    let mut workspace = WeightedMatchingWorkspace::new();
    workspace.maximum_weight(&graph, &weights).unwrap();
    assert!(workspace.blossoms() >= u64::from(LAYERS) / 2);
}
