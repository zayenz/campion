//! The public behaviour of the weighted matching checker and its brute-force oracles.
//!
//! No solver exists yet, so the property tests plant a certificate: they choose a
//! matching and its duals first, then derive weights that make the claim optimal. The
//! oracle then decides independently whether the checker was right.

use std::iter::zip;

use campion_core::{Solution, SolutionChecker};
use campion_graph::brute_force::{
    BestMatching, BruteForceError, MAX_EDGES, maximum_cardinality_matching, maximum_matching_size,
    maximum_weight_matching,
};
use campion_graph::matching::{Blossom, Duals, FlatDuals, Violation, WeightError, WeightedInstance, maximum_matching};
use campion_graph::spanning::ForestError;
use campion_graph::{EdgeId, Graph, NodeId};
use campion_testkit::property_config;
use proptest::collection::vec;
use proptest::prelude::*;

fn edges(ids: &[u32]) -> Vec<EdgeId> {
    ids.iter().copied().map(EdgeId::new).collect()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

fn graph(node_count: u32, ends: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends.iter().copied().unzip();
    Graph::from_edges(node_count, &sources, &targets).unwrap()
}

fn blossom<C>(ids: &[u32], dual: C) -> Blossom<C> {
    Blossom {
        nodes: nodes(ids),
        dual,
    }
}

fn node_duals<C>(doubled_nodes: Vec<C>) -> Duals<C> {
    Duals {
        doubled_nodes,
        blossoms: Vec::new(),
    }
}

fn triangle() -> Graph {
    graph(3, &[(0, 1), (1, 2), (2, 0)])
}

/// The equal triangle needs its blossom: without one, each node dual must be 1, and the
/// free node may not carry that.
fn triangle_duals() -> Duals<i64> {
    Duals {
        doubled_nodes: vec![0, 0, 0],
        blossoms: vec![blossom(&[0, 1, 2], 2)],
    }
}

/// A heavy triangle inside a light five-cycle of blossom duals.
fn nested_graph() -> Graph {
    graph(5, &[(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 0)])
}

const NESTED_WEIGHTS: [i64; 6] = [2, 2, 2, 1, 1, 1];

fn nested_duals() -> Duals<i64> {
    Duals {
        doubled_nodes: vec![0; 5],
        blossoms: vec![blossom(&[0, 1, 2, 3, 4], 1), blossom(&[0, 1, 2], 1)],
    }
}

fn path() -> Graph {
    graph(4, &[(0, 1), (1, 2), (2, 3)])
}

const PATH_WEIGHTS: [i64; 3] = [1, 10, 1];

/// A star whose edges all lose weight, so that its duals must go negative.
fn losing_star() -> Graph {
    graph(3, &[(0, 1), (0, 2)])
}

const LOSING_WEIGHTS: [i64; 2] = [-2, -4];

#[test]
fn hand_built_maximum_weight_claims_pass() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2, 2, 2]).unwrap();
    assert_eq!(instance.check_maximum_weight(&edges(&[0]), &triangle_duals()), Ok(()));

    let nested = nested_graph();
    let instance = WeightedInstance::new(&nested, &NESTED_WEIGHTS).unwrap();
    assert_eq!(instance.check_maximum_weight(&edges(&[0, 3]), &nested_duals()), Ok(()));

    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &node_duals(vec![0, 10, 10, 0])),
        Ok(())
    );

    assert_eq!(maximum_weight_matching(&nested, &NESTED_WEIGHTS).unwrap().weight, 3);
}

#[test]
fn hand_built_maximum_cardinality_claims_pass() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    let duals = node_duals(vec![-8, 10, 10, -8]);
    assert_eq!(instance.check_maximum_cardinality(&edges(&[0, 2]), &duals, &[]), Ok(()));

    let star = losing_star();
    let instance = WeightedInstance::new(&star, &LOSING_WEIGHTS).unwrap();
    let duals = node_duals(vec![-2, -2, -2]);
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[0]), &duals, &nodes(&[0])),
        Ok(())
    );

    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2, 2, 2]).unwrap();
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[1]), &triangle_duals(), &[]),
        Ok(())
    );
}

/// Each check gives the same verdict on the flat form as on the nested one, for passing
/// claims and for wrong ones of every kind of fault.
#[test]
fn the_flat_checks_agree_with_the_nested_checks() {
    let path = path();
    let path_instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    let nested = nested_graph();
    let nested_instance = WeightedInstance::new(&nested, &NESTED_WEIGHTS).unwrap();
    let crossing = Duals {
        doubled_nodes: vec![0; 5],
        blossoms: vec![blossom(&[0, 1, 2], 0), blossom(&[2, 3, 4], 0)],
    };
    let mut not_full = nested_duals();
    not_full.blossoms[1].dual = 2;
    let claims = [
        (&nested_instance, edges(&[0, 3]), nested_duals(), Ok(())),
        (&nested_instance, edges(&[1]), nested_duals(), Err(())),
        (&nested_instance, edges(&[0, 3]), crossing, Err(())),
        (&nested_instance, edges(&[0, 3]), not_full, Err(())),
        (&path_instance, edges(&[1]), node_duals(vec![0, 10, 10, 0]), Ok(())),
        (&path_instance, edges(&[1]), node_duals(vec![0, 0, 20, 0]), Err(())),
        (
            &path_instance,
            edges(&[0, 2]),
            node_duals(vec![-8, 10, 10, -8]),
            Err(()),
        ),
        (&path_instance, edges(&[1]), node_duals(vec![0, 10, 10]), Err(())),
    ];

    for (instance, claimed, duals, expected) in claims {
        let flat = FlatDuals::from(&duals);
        assert_eq!(Duals::from(&flat), duals);

        let verdict = instance.check_maximum_weight(&claimed, &duals);
        assert_eq!(verdict.map_err(|_| ()), expected);
        assert_eq!(instance.check_maximum_weight_flat(&claimed, &flat), verdict);
        assert_eq!(
            instance.check_maximum_cardinality_flat(&claimed, &flat, &[]),
            instance.check_maximum_cardinality(&claimed, &duals, &[])
        );
        assert_eq!(
            instance.check_minimum_perfect_flat(&claimed, &flat),
            instance.check_minimum_perfect(&claimed, &duals)
        );
    }
}

#[test]
fn an_edge_whose_duals_fall_short_is_refused() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    // The matched edge is tight, but its neighbour is worth more than its duals.
    let duals = node_duals(vec![0, 0, 20, 0]);
    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &duals),
        Err(Violation::NegativeSlack { edge: EdgeId::new(0) })
    );
}

#[test]
fn a_wrong_dual_on_a_matched_edge_is_refused() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    let duals = node_duals(vec![0, 10, 12, 0]);
    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &duals),
        Err(Violation::SlackOnMatched { edge: EdgeId::new(1) })
    );
}

/// The lighter matching of the path keeps its slack rules and fails on its free nodes.
#[test]
fn a_lighter_matching_has_no_passing_duals() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [1_i64, 3];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![0, 2, 4])),
        Err(Violation::FreeNodeDual { node: NodeId::new(2) })
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![-4, 6, 0])),
        Err(Violation::NegativeNodeDual { node: NodeId::new(0) })
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![2, 0, 0])),
        Err(Violation::NegativeSlack { edge: EdgeId::new(1) })
    );
}

#[test]
fn maximum_weight_requires_non_negative_node_duals() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0, 2]), &node_duals(vec![-8, 10, 10, -8])),
        Err(Violation::NegativeNodeDual { node: NodeId::new(0) })
    );
}

#[test]
fn maximum_weight_requires_a_zero_dual_on_free_nodes() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &node_duals(vec![2, 10, 10, 0])),
        Err(Violation::FreeNodeDual { node: NodeId::new(0) })
    );
}

#[test]
fn maximum_cardinality_requires_the_lowest_dual_on_free_nodes() {
    let star = losing_star();
    let instance = WeightedInstance::new(&star, &LOSING_WEIGHTS).unwrap();
    let barrier = nodes(&[0]);

    // Node 1 sets the lowest dual, and the free node 2 stays above it.
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[0]), &node_duals(vec![0, -4, 0]), &barrier),
        Err(Violation::FreeNodeDual { node: NodeId::new(2) })
    );
    // With no negative dual the floor is zero, not the lowest dual.
    let positive = node_duals(vec![2, 2, 2]);
    let weights = [2_i64, 1];
    let instance = WeightedInstance::new(&star, &weights).unwrap();
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[0]), &positive, &barrier),
        Err(Violation::FreeNodeDual { node: NodeId::new(2) })
    );
}

/// The lighter edge of the star is as large as the heavier one, and the free node's dual
/// rule is what refuses it: it would have to sit below the duals that its edge needs.
#[test]
fn maximum_cardinality_refuses_a_lighter_matching_of_the_same_size() {
    let star = losing_star();
    let instance = WeightedInstance::new(&star, &LOSING_WEIGHTS).unwrap();
    let barrier = nodes(&[0]);

    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[1]), &node_duals(vec![-4, -4, -4]), &barrier),
        Err(Violation::NegativeSlack { edge: EdgeId::new(0) })
    );
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[1]), &node_duals(vec![0, -8, -8]), &barrier),
        Err(Violation::NegativeSlack { edge: EdgeId::new(0) })
    );
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[1]), &node_duals(vec![0, -4, -8]), &barrier),
        Err(Violation::FreeNodeDual { node: NodeId::new(1) })
    );
}

/// The free-node rule passes this smaller matching, as it does in `verifyOptimum`, so a
/// check that stopped there would call it a largest matching. Only the barrier refuses it.
#[test]
fn maximum_cardinality_refuses_a_smaller_matching_that_the_duals_pass() {
    let path = path();
    let instance = WeightedInstance::new(&path, &PATH_WEIGHTS).unwrap();
    let duals = node_duals(vec![0, 10, 10, 0]);
    let middle = edges(&[1]);
    assert_eq!(instance.check_maximum_weight(&middle, &duals), Ok(()));

    assert_eq!(
        instance.check_maximum_cardinality(&middle, &duals, &[]),
        Err(Violation::BarrierBound { bound: 2, matching: 1 })
    );
    assert_eq!(
        instance.check_maximum_cardinality(&middle, &duals, &nodes(&[1, 2])),
        Err(Violation::BarrierBound { bound: 2, matching: 1 })
    );
    let exact_barrier = maximum_matching(&path).barrier;
    assert!(
        instance
            .check_maximum_cardinality(&middle, &duals, &exact_barrier)
            .is_err()
    );
}

#[test]
fn a_barrier_counts_finite_edges_alone() {
    // The outer edges are forbidden, so the middle edge is a largest matching.
    let path = path();
    let weights = [i64::MAX, 10, i64::MAX];
    let instance = WeightedInstance::new(&path, &weights).unwrap();
    let duals = node_duals(vec![0, 10, 10, 0]);
    assert_eq!(instance.check_maximum_cardinality(&edges(&[1]), &duals, &[]), Ok(()));
}

#[test]
fn an_infinite_edge_is_absent() {
    let triangle = triangle();
    let weights = [2, i64::MAX, 2];
    let instance = WeightedInstance::new(&triangle, &weights).unwrap();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![4, 0, 0])),
        Ok(())
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &node_duals(vec![0, 0, 0])),
        Err(Violation::ForbiddenEdge { edge: EdgeId::new(1) })
    );
}

#[test]
fn a_self_loop_is_inert() {
    let graph = graph(2, &[(0, 0), (0, 1)]);
    let weights = [100_i64, 3];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &node_duals(vec![6, 0])),
        Ok(())
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![6, 0])),
        Err(Violation::SelfLoop { edge: EdgeId::new(0) })
    );
}

#[test]
fn each_parallel_edge_needs_its_own_slack() {
    let graph = graph(2, &[(0, 1), (0, 1)]);
    let weights = [3_i64, 5];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[1]), &node_duals(vec![10, 0])),
        Ok(())
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![6, 0])),
        Err(Violation::NegativeSlack { edge: EdgeId::new(1) })
    );
}

#[test]
fn a_claim_that_is_no_matching_is_refused() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2, 2, 2]).unwrap();
    let duals = triangle_duals();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[3]), &duals),
        Err(Violation::UnknownEdge { edge: EdgeId::new(3) })
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0, 1]), &duals),
        Err(Violation::SharedNode { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0, 0]), &duals),
        Err(Violation::SharedNode { node: NodeId::new(0) })
    );
}

#[test]
fn crossing_blossoms_are_refused() {
    let isolated = graph(5, &[]);
    let instance = WeightedInstance::new(&isolated, &[0_i64; 0]).unwrap();
    let claim = |blossoms| Duals {
        doubled_nodes: vec![0; 5],
        blossoms,
    };

    assert_eq!(
        instance.check_maximum_weight(&[], &claim(vec![blossom(&[0, 1, 2], 0), blossom(&[2, 3, 4], 0)])),
        Err(Violation::NotLaminar { first: 0, second: 1 })
    );
    // A larger blossom that takes only part of a smaller one crosses it too.
    let wider = graph(7, &[]);
    let instance = WeightedInstance::new(&wider, &[0_i64; 0]).unwrap();
    let crossing = Duals {
        doubled_nodes: vec![0; 7],
        blossoms: vec![blossom(&[0, 1, 3, 4, 5], 0), blossom(&[0, 1, 2], 0)],
    };
    assert_eq!(
        instance.check_maximum_weight(&[], &crossing),
        Err(Violation::NotLaminar { first: 0, second: 1 })
    );
}

#[test]
fn a_crossing_hidden_behind_a_nested_blossom_is_refused() {
    let graph = graph(9, &[]);
    let instance = WeightedInstance::new(&graph, &[0_i64; 0]).unwrap();
    // The first two nest, and the third crosses the inner one through the outer one.
    let duals = Duals {
        doubled_nodes: vec![0; 9],
        blossoms: vec![
            blossom(&[0, 1, 2], 0),
            blossom(&[0, 1, 2, 3, 4], 0),
            blossom(&[2, 5, 6, 7, 8], 0),
        ],
    };
    assert_eq!(
        instance.check_maximum_weight(&[], &duals),
        Err(Violation::NotLaminar { first: 1, second: 2 })
    );
}

#[test]
fn equal_blossoms_are_refused() {
    let graph = graph(3, &[]);
    let instance = WeightedInstance::new(&graph, &[0_i64; 0]).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 3],
        blossoms: vec![blossom(&[0, 1, 2], 0), blossom(&[2, 1, 0], 0)],
    };
    assert_eq!(
        instance.check_maximum_weight(&[], &duals),
        Err(Violation::NotLaminar { first: 0, second: 1 })
    );
}

#[test]
fn disjoint_and_nested_blossoms_pass_in_any_order() {
    let graph = graph(8, &[]);
    let instance = WeightedInstance::new(&graph, &[0_i64; 0]).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 8],
        blossoms: vec![
            blossom(&[5, 6, 7], 0),
            blossom(&[4, 3, 2, 1, 0], 0),
            blossom(&[1, 0, 2], 0),
        ],
    };
    assert_eq!(instance.check_maximum_weight(&[], &duals), Ok(()));
}

/// Four nodes are not an odd set, so a matching may hold two edges among them. Allowing
/// this set would prove the single edge optimal.
#[test]
fn an_even_blossom_is_refused() {
    let graph = graph(4, &[(0, 1), (2, 3)]);
    let weights = [2_i64, 2];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 4],
        blossoms: vec![blossom(&[0, 1, 2, 3], 2)],
    };
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &duals),
        Err(Violation::BlossomSize { blossom: 0, nodes: 4 })
    );
}

#[test]
fn a_blossom_of_one_node_is_refused() {
    let graph = graph(2, &[]);
    let instance = WeightedInstance::new(&graph, &[0_i64; 0]).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 2],
        blossoms: vec![blossom(&[1], 0)],
    };
    assert_eq!(
        instance.check_maximum_weight(&[], &duals),
        Err(Violation::BlossomSize { blossom: 0, nodes: 1 })
    );
}

#[test]
fn a_blossom_of_unknown_or_repeated_nodes_is_refused() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2_i64, 2, 2]).unwrap();
    let claim = |blossom| Duals {
        doubled_nodes: vec![0; 3],
        blossoms: vec![blossom],
    };

    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &claim(blossom(&[0, 1, 3], 2))),
        Err(Violation::UnknownNode { node: NodeId::new(3) })
    );
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &claim(blossom(&[0, 1, 1], 2))),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
}

#[test]
fn a_negative_blossom_dual_is_refused() {
    let triangle = triangle();
    let weights = [0_i64, 0, 0];
    let instance = WeightedInstance::new(&triangle, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![2, 2, 2],
        blossoms: vec![blossom(&[0, 1, 2], -2)],
    };
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &duals),
        Err(Violation::NegativeBlossomDual { blossom: 0 })
    );
}

/// The triangle's blossom pays for every edge, so the empty matching fails only on
/// fullness. Its weight of zero is below the true two.
#[test]
fn a_blossom_with_a_positive_dual_must_be_full() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2, 2, 2]).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&[], &triangle_duals()),
        Err(Violation::NotFull { blossom: 0 })
    );
}

#[test]
fn a_blossom_with_a_zero_dual_need_not_be_full() {
    let triangle = triangle();
    let weights = [0_i64, 0, 0];
    let instance = WeightedInstance::new(&triangle, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 3],
        blossoms: vec![blossom(&[0, 1, 2], 0)],
    };
    assert_eq!(instance.check_maximum_weight(&[], &duals), Ok(()));
}

#[test]
fn nested_blossoms_both_count_towards_an_inner_edge() {
    let nested = nested_graph();
    let instance = WeightedInstance::new(&nested, &NESTED_WEIGHTS).unwrap();
    let mut duals = nested_duals();

    duals.blossoms[1].dual = 0;
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0, 3]), &duals),
        Err(Violation::NegativeSlack { edge: EdgeId::new(0) })
    );
}

#[test]
fn the_node_duals_must_fit_the_graph() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2_i64, 2, 2]).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![0, 0])),
        Err(Violation::NodeDualCount { expected: 3, duals: 2 })
    );
}

#[test]
fn duals_out_of_range_are_refused() {
    let triangle = triangle();
    let instance = WeightedInstance::new(&triangle, &[2, 2, 2]).unwrap();

    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![i64::MAX, 0, 0])),
        Err(Violation::NodeDualRange { node: NodeId::new(0) })
    );
    let duals = Duals {
        doubled_nodes: vec![0; 3],
        blossoms: vec![blossom(&[0, 1, 2], i64::MAX)],
    };
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &duals),
        Err(Violation::BlossomDualRange { blossom: 0 })
    );
}

/// Saturation could otherwise turn each of these into a slack of zero or above.
#[test]
fn a_slack_that_would_saturate_is_refused() {
    let edge = EdgeId::new(0);
    let graph = graph(2, &[(0, 1)]);
    let large = i64::MAX - 1;

    let weights = [0];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&[], &node_duals(vec![large, large])),
        Err(Violation::SlackRange { edge })
    );

    let weights = [i64::MIN];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&[], &node_duals(vec![0, 0])),
        Err(Violation::SlackRange { edge })
    );

    let weights = [large];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![large, large])),
        Err(Violation::SlackRange { edge })
    );
}

#[test]
fn nested_duals_that_would_saturate_are_refused() {
    let graph = graph(5, &[(0, 1)]);
    let weights = [0];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0; 5],
        blossoms: vec![
            blossom(&[0, 1, 2], i64::MAX - 1),
            blossom(&[0, 1, 2, 3, 4], i64::MAX - 1),
        ],
    };
    assert_eq!(
        instance.check_maximum_weight(&edges(&[0]), &duals),
        Err(Violation::SlackRange { edge: EdgeId::new(0) })
    );
}

#[test]
fn invalid_weights_are_refused() {
    let triangle = triangle();
    assert_eq!(
        WeightedInstance::new(&triangle, &[1_i64, 2]).unwrap_err(),
        WeightError::WeightCount { edges: 3, weights: 2 }
    );
    assert_eq!(
        WeightedInstance::new(&triangle, &[1.0, f64::NAN, 2.0]).unwrap_err(),
        WeightError::InvalidWeight { edge: EdgeId::new(1) }
    );
    assert_eq!(
        WeightedInstance::new(&triangle, &[1.0, 2.0, f64::NEG_INFINITY]).unwrap_err(),
        WeightError::InvalidWeight { edge: EdgeId::new(2) }
    );
}

#[test]
fn f64_claims_are_checked_like_i64_claims() {
    let triangle = triangle();
    let weights = [1.5, 1.5, 1.5];
    let instance = WeightedInstance::new(&triangle, &weights).unwrap();
    let duals = Duals {
        doubled_nodes: vec![0.0; 3],
        blossoms: vec![blossom(&[0, 1, 2], 1.5)],
    };
    assert_eq!(instance.check_maximum_weight(&edges(&[0]), &duals), Ok(()));
    assert_eq!(instance.check_maximum_cardinality(&edges(&[0]), &duals, &[]), Ok(()));
    assert_eq!(
        instance.check_maximum_weight(&[], &duals),
        Err(Violation::NotFull { blossom: 0 })
    );
}

#[test]
fn f64_duals_must_be_finite_numbers() {
    let triangle = triangle();
    let weights = [1.0, 1.0, 1.0];
    let instance = WeightedInstance::new(&triangle, &weights).unwrap();

    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(
            instance.check_maximum_weight(&edges(&[0]), &node_duals(vec![bad, 0.0, 0.0])),
            Err(Violation::NodeDualRange { node: NodeId::new(0) })
        );
        let duals = Duals {
            doubled_nodes: vec![0.0; 3],
            blossoms: vec![blossom(&[0, 1, 2], bad)],
        };
        assert_eq!(
            instance.check_maximum_weight(&edges(&[0]), &duals),
            Err(Violation::BlossomDualRange { blossom: 0 })
        );
    }
}

#[test]
fn f64_overflow_in_a_slack_is_refused() {
    let graph = graph(2, &[(0, 1)]);
    let weights = [0.0];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    assert_eq!(
        instance.check_maximum_weight(&[], &node_duals(vec![f64::MAX, f64::MAX])),
        Err(Violation::SlackRange { edge: EdgeId::new(0) })
    );
}

/// This is why the documentation calls `f64` checks advisory: duals of 2¹⁰⁰ round the
/// weights away, and the lighter edge passes.
#[test]
fn f64_rounding_can_hide_a_better_matching() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let weights = [1.0, 3.0];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();
    let large = 2.0_f64.powi(100);

    let duals = node_duals(vec![-large, large, -large]);
    assert_eq!(
        instance.check_maximum_cardinality(&edges(&[0]), &duals, &nodes(&[1])),
        Ok(())
    );
    assert_eq!(maximum_weight_matching(&graph, &weights).unwrap().weight, 3.0);
}

#[test]
fn the_cost_of_a_claim_is_its_weight() {
    let nested = nested_graph();
    let instance = WeightedInstance::new(&nested, &NESTED_WEIGHTS).unwrap();

    assert_eq!(instance.recompute_cost(&edges(&[3, 0])), Ok(3));
    assert_eq!(instance.recompute_cost(&Vec::new()), Ok(0));
    assert_eq!(instance.check(&Solution::new(edges(&[0, 3]), 3).unwrap()), Ok(()));
    assert!(instance.check(&Solution::new(edges(&[0, 3]), 4).unwrap()).is_err());
    assert_eq!(
        instance.recompute_cost(&edges(&[0, 1])),
        Err(Violation::SharedNode { node: NodeId::new(1) })
    );
}

#[test]
fn a_total_out_of_range_is_refused() {
    let graph = graph(4, &[(0, 1), (2, 3), (1, 2)]);
    let large = i64::MAX - 1;
    let weights = [large, large, i64::MAX];
    let instance = WeightedInstance::new(&graph, &weights).unwrap();

    assert_eq!(instance.recompute_cost(&edges(&[0, 1])), Err(Violation::TotalRange));
    assert_eq!(
        instance.recompute_cost(&edges(&[2])),
        Err(Violation::ForbiddenEdge { edge: EdgeId::new(2) })
    );
}

#[test]
fn the_oracles_differ_where_size_costs_weight() {
    let path = path();
    assert_eq!(
        maximum_weight_matching(&path, &PATH_WEIGHTS),
        Ok(BestMatching {
            edges: edges(&[1]),
            weight: 10
        })
    );
    assert_eq!(
        maximum_cardinality_matching(&path, &PATH_WEIGHTS),
        Ok(BestMatching {
            edges: edges(&[0, 2]),
            weight: 2
        })
    );
}

#[test]
fn maximum_weight_leaves_a_negative_edge_out() {
    let star = losing_star();
    assert_eq!(
        maximum_weight_matching(&star, &LOSING_WEIGHTS),
        Ok(BestMatching {
            edges: Vec::new(),
            weight: 0
        })
    );
    assert_eq!(
        maximum_cardinality_matching(&star, &LOSING_WEIGHTS),
        Ok(BestMatching {
            edges: edges(&[0]),
            weight: -2
        })
    );
}

#[test]
fn the_oracles_prefer_the_heavier_of_equal_sizes() {
    let square = graph(4, &[(0, 1), (2, 3), (1, 2), (3, 0)]);
    let weights = [1_i64, 1, 3, 4];
    assert_eq!(
        maximum_cardinality_matching(&square, &weights).unwrap().edges,
        edges(&[2, 3])
    );
}

#[test]
fn the_oracles_ignore_self_loops_and_infinite_edges() {
    let graph = graph(3, &[(0, 0), (0, 1), (1, 2)]);
    let weights = [100, i64::MAX, 2];
    for oracle in [maximum_weight_matching::<i64>, maximum_cardinality_matching::<i64>] {
        assert_eq!(
            oracle(&graph, &weights),
            Ok(BestMatching {
                edges: edges(&[2]),
                weight: 2
            })
        );
    }
}

#[test]
fn the_oracles_serve_f64() {
    let path = path();
    let weights = [0.5, 2.5, 0.5];
    assert_eq!(maximum_weight_matching(&path, &weights).unwrap().weight, 2.5);
    assert_eq!(maximum_cardinality_matching(&path, &weights).unwrap().weight, 1.0);
}

#[test]
fn the_oracles_handle_a_graph_without_edges() {
    let graph = graph(3, &[]);
    assert_eq!(
        maximum_weight_matching::<i64>(&graph, &[]),
        Ok(BestMatching {
            edges: Vec::new(),
            weight: 0
        })
    );
}

#[test]
fn the_oracles_refuse_too_many_candidates() {
    let edge_count = MAX_EDGES as u32 + 1;
    let ends: Vec<(u32, u32)> = (0..edge_count).map(|edge| (0, edge + 1)).collect();
    let graph = graph(edge_count + 1, &ends);
    let weights = vec![1_i64; ends.len()];
    assert_eq!(
        maximum_weight_matching(&graph, &weights),
        Err(BruteForceError::TooManyEdges { edges: ends.len() })
    );

    // A self-loop and an infinite edge are no candidates, so this one fits.
    let mut sparing = vec![1; ends.len()];
    sparing[0] = i64::MAX;
    assert_eq!(maximum_cardinality_matching(&graph, &sparing).unwrap().weight, 1);
}

#[test]
fn the_oracles_refuse_bad_weights() {
    let path = path();
    assert_eq!(
        maximum_weight_matching(&path, &[1_i64, 2]),
        Err(BruteForceError::Invalid(ForestError::WeightCount {
            edges: 3,
            weights: 2
        }))
    );
    assert_eq!(
        maximum_cardinality_matching(&path, &[1.0, f64::NAN, 2.0]),
        Err(BruteForceError::Invalid(ForestError::InvalidWeight {
            edge: EdgeId::new(1)
        }))
    );
    let large = i64::MAX - 1;
    assert_eq!(
        maximum_weight_matching(&path, &[large, large, large]),
        Err(BruteForceError::Invalid(ForestError::Overflow))
    );
}

/// A claim built so that its duals prove it: a graph, weights, a matching of the pairs
/// (0, 1), (2, 3) and so on, and nested blossoms of the first 3, 5, ... nodes.
#[derive(Debug)]
struct Planted {
    graph: Graph,
    weights: Vec<i64>,
    matching: Vec<EdgeId>,
    duals: Duals<i64>,
    /// Per edge, how far its duals exceed its weight, in doubled units.
    doubled_slacks: Vec<i64>,
}

const PLANTED_NODES: u32 = 8;

/// Returns the claim with `pairs` matched pairs. `half_duals` holds half of each matched
/// node's doubled dual, `blossom_duals` the dual of each prefix, and `extra_edges` the ends
/// and the slack of each edge that is not matched.
fn planted(pairs: u32, half_duals: &[i64], blossom_duals: &[i64], extra_edges: &[(u32, u32, i64)]) -> Planted {
    let matched_nodes = 2 * pairs;
    let doubled_nodes: Vec<i64> = (0..PLANTED_NODES)
        .map(|node| {
            if node < matched_nodes {
                2 * half_duals[node as usize]
            } else {
                0
            }
        })
        .collect();
    // A prefix of 2k + 1 nodes holds k matched pairs, so it is full while k is at most `pairs`.
    let blossoms: Vec<Blossom<i64>> = zip([3, 5, 7], blossom_duals)
        .take(pairs as usize)
        .map(|(size, &dual)| blossom(&(0..size).collect::<Vec<u32>>(), dual))
        .collect();
    let shared = |first: u32, second: u32| -> i64 {
        let is_in = |blossom: &&Blossom<i64>| {
            let held = |id: u32| blossom.nodes.contains(&NodeId::new(id));
            held(first) && held(second)
        };
        blossoms.iter().filter(is_in).map(|blossom| blossom.dual).sum()
    };
    let tight_weight = |first: u32, second: u32| {
        (doubled_nodes[first as usize] + doubled_nodes[second as usize]) / 2 + shared(first, second)
    };

    let mut ends: Vec<(u32, u32)> = (0..pairs).map(|pair| (2 * pair, 2 * pair + 1)).collect();
    let mut weights: Vec<i64> = ends
        .iter()
        .map(|&(first, second)| tight_weight(first, second))
        .collect();
    let mut doubled_slacks = vec![0; ends.len()];
    for &(first, second, slack) in extra_edges {
        ends.push((first, second));
        weights.push(tight_weight(first, second) - slack);
        doubled_slacks.push(2 * slack);
    }
    Planted {
        graph: graph(PLANTED_NODES, &ends),
        weights,
        matching: (0..pairs).map(EdgeId::new).collect(),
        duals: Duals {
            doubled_nodes,
            blossoms,
        },
        doubled_slacks,
    }
}

fn planted_claim() -> impl Strategy<Value = Planted> {
    let extra_edge = (0..PLANTED_NODES, 0..PLANTED_NODES, 0..6_i64);
    (
        0..=4_u32,
        vec(0..6_i64, 8),
        vec(0..4_i64, 3),
        vec(extra_edge, 0..=MAX_EDGES - 4),
    )
        .prop_map(|(pairs, half_duals, blossom_duals, extra_edges)| {
            let extra_edges: Vec<(u32, u32, i64)> = extra_edges
                .into_iter()
                .filter(|(first, second, _)| first != second)
                .collect();
            planted(pairs, &half_duals, &blossom_duals, &extra_edges)
        })
}

/// Moves every node dual down by 2·`shift` and every weight down by the same, which
/// leaves each slack alone and puts the free nodes at the lowest dual.
fn shifted(claim: &Planted, shift: i64) -> (Vec<i64>, Duals<i64>) {
    let weights = claim.weights.iter().map(|weight| weight - 2 * shift).collect();
    let duals = Duals {
        doubled_nodes: claim.duals.doubled_nodes.iter().map(|dual| dual - 2 * shift).collect(),
        blossoms: claim.duals.blossoms.clone(),
    };
    (weights, duals)
}

fn claimed_weight(weights: &[i64], matching: &[EdgeId]) -> i64 {
    matching.iter().map(|edge| weights[edge.index()]).sum()
}

proptest! {
    #![proptest_config(property_config())]

    /// The checker accepts each planted claim, and the oracle confirms the claim optimal.
    #[test]
    fn planted_maximum_weight_claims_are_optimal(claim in planted_claim()) {
        let instance = WeightedInstance::new(&claim.graph, &claim.weights).unwrap();
        prop_assert_eq!(instance.check_maximum_weight(&claim.matching, &claim.duals), Ok(()));

        let best = maximum_weight_matching(&claim.graph, &claim.weights).unwrap();
        prop_assert_eq!(best.weight, claimed_weight(&claim.weights, &claim.matching));
    }

    /// Raising a weight past its slack makes the claim unproven, and the checker notices,
    /// whether or not the claim stays optimal.
    #[test]
    fn a_weight_above_its_duals_is_refused(claim in planted_claim(), pick in any::<prop::sample::Index>()) {
        prop_assume!(!claim.weights.is_empty());
        let position = pick.index(claim.weights.len());
        let mut weights = claim.weights.clone();
        weights[position] += claim.doubled_slacks[position] / 2 + 1;

        let instance = WeightedInstance::new(&claim.graph, &weights).unwrap();
        let verdict = instance.check_maximum_weight(&claim.matching, &claim.duals);
        prop_assert!(matches!(verdict, Err(Violation::NegativeSlack { .. })), "{verdict:?}");
    }

    /// With a barrier from the cardinality solver, a shifted claim passes exactly when it
    /// is a largest matching, and then the oracle confirms its weight.
    #[test]
    fn planted_maximum_cardinality_claims_are_optimal(claim in planted_claim(), shift in 0..5_i64) {
        let (weights, duals) = shifted(&claim, shift);
        let instance = WeightedInstance::new(&claim.graph, &weights).unwrap();
        let barrier = maximum_matching(&claim.graph).barrier;
        let verdict = instance.check_maximum_cardinality(&claim.matching, &duals, &barrier);

        let largest = maximum_matching_size(&claim.graph).unwrap() as usize;
        if claim.matching.len() == largest {
            prop_assert_eq!(verdict, Ok(()));
            let best = maximum_cardinality_matching(&claim.graph, &weights).unwrap();
            prop_assert_eq!(best.edges.len(), largest);
            prop_assert_eq!(best.weight, claimed_weight(&weights, &claim.matching));
        } else {
            prop_assert_eq!(
                verdict,
                Err(Violation::BarrierBound { bound: largest, matching: claim.matching.len() })
            );
        }
    }

    /// With unit weights, the heaviest matching is a largest one, which the older oracle
    /// counts in its own way.
    #[test]
    fn unit_weights_give_the_largest_matching(claim in planted_claim()) {
        let weights = vec![1; claim.weights.len()];
        let size = maximum_matching_size(&claim.graph).unwrap();

        prop_assert_eq!(maximum_weight_matching(&claim.graph, &weights).unwrap().weight, i64::from(size));
        let best = maximum_cardinality_matching(&claim.graph, &claim.weights).unwrap();
        prop_assert_eq!(best.edges.len(), size as usize);
    }

    /// Whatever the oracle returns is a matching of the claimed weight, by the checker.
    #[test]
    fn the_oracles_return_real_matchings(claim in planted_claim()) {
        let instance = WeightedInstance::new(&claim.graph, &claim.weights).unwrap();
        for best in [
            maximum_weight_matching(&claim.graph, &claim.weights).unwrap(),
            maximum_cardinality_matching(&claim.graph, &claim.weights).unwrap(),
        ] {
            prop_assert_eq!(instance.recompute_cost(&best.edges), Ok(best.weight));
        }
    }
}
