//! The exact one-dimensional solver `campion_clustering::kmeans_1d` against the oracle,
//! under permutation, as k grows, and on what it refuses.

use std::time::Duration;

use campion_clustering::generators::{LineClusters, line_clusters, uniform_points};
use campion_clustering::kmeans::{Instance, NumericRangeError};
use campion_clustering::kmeans_1d::{KMeans1dError, solve};
use campion_clustering::{Coordinate, Points, PointsView, brute_force};
use campion_core::{Limits, Outcome, SolutionChecker};
use campion_testkit::{property_config, proven_optimum, shuffled};
use proptest::prelude::*;

/// Returns the DP's optimum, after the checker confirms its claim.
fn optimum<T: Coordinate>(points: PointsView<'_, T>, clusters: usize) -> f64 {
    let instance = Instance::new(points, clusters).unwrap();
    let report = solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap()
}

/// Asserts that the DP's clustering has the oracle's optimal SSE, both recomputed by the
/// checker, for every k.
fn assert_agrees_with_the_oracle(points: &Points<f64>) {
    for clusters in 1..=points.view().point_count() {
        let instance = Instance::new(points.view(), clusters).unwrap();
        let Outcome::Optimal { solution: found, .. } = solve(&instance, Limits::default()).unwrap().outcome else {
            panic!("a complete solve was not optimal");
        };
        let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
        let oracle = proven_optimum(&instance, &oracle.outcome).unwrap();
        let sse = instance.recompute_cost(found.assignment()).unwrap();
        // The oracle minimises the checker's SSE over every partition, the DP's among
        // them, so only rounding in the checker can tell two optimal partitions apart.
        assert!(
            sse - oracle <= 1e-9 * oracle.max(1.0),
            "{:?} with k = {clusters}: {sse} is above the optimum {oracle}",
            points.view().coordinates()
        );
    }
}

fn line(points: usize, clusters: usize, spread: u32, offset: f64, seed: u64) -> Points<f64> {
    let line = LineClusters {
        points,
        clusters,
        spacing: 10,
        spread,
        offset,
        seed,
    };
    line_clusters(&line).unwrap()
}

fn points(values: &[f64]) -> Points<f64> {
    Points::new(values.to_vec(), values.len(), 1).unwrap()
}

#[test]
fn a_hand_checked_optimum() {
    // 0, 3, 5, 9 in two clusters: {0, 3} and {5, 9} cost 4.5 + 8, below the split at
    // the widest gap, {0, 3, 5} and {9}, which costs 12⅔.
    let points = points(&[9.0, 0.0, 3.0, 5.0]);
    let instance = Instance::new(points.view(), 2).unwrap();
    let Outcome::Optimal {
        solution: clustering, ..
    } = solve(&instance, Limits::default()).unwrap().outcome
    else {
        panic!("a complete solve was not optimal");
    };
    assert_eq!(clustering.assignment().labels, [1, 0, 0, 1]);
    assert_eq!(clustering.assignment().centroids, [1.5, 7.0]);
    assert_eq!(clustering.cost(), 12.5);
}

#[test]
fn the_dp_agrees_with_the_oracle_on_generated_points() {
    for seed in 0..4 {
        let uniform = uniform_points::<f64>(9, 1, -100.0..100.0, seed).unwrap();
        assert_agrees_with_the_oracle(&uniform);
        // A spread of 1 on 10 points gives repeated values.
        assert_agrees_with_the_oracle(&line(10, 3, 1, 0.0, seed));
        assert_agrees_with_the_oracle(&line(9, 2, 0, 0.0, seed));
        // Large translated coordinates, where the raw segment formula cancels.
        assert_agrees_with_the_oracle(&line(10, 3, 3, 1e12, seed));
    }
}

#[test]
fn the_dp_agrees_with_the_oracle_on_tightly_spaced_values() {
    let tight: Vec<f64> = [0, 1, 3, 7, 8, 12, 13, 14]
        .into_iter()
        .map(|step| 1.0 + f64::from(step) * 1e-12)
        .collect();
    assert_agrees_with_the_oracle(&points(&tight));
}

#[test]
fn the_dp_agrees_with_the_oracle_on_cancellation_sensitive_segments() {
    // Two tight groups far from the middle point on either side: centring alone leaves
    // each group's raw segment formula with an error far above the gaps that decide
    // where a third cluster goes.
    assert_agrees_with_the_oracle(&points(&[0.0, 1.0, 2.0, 1e12, 1e12 + 1.0, 1e12 + 5.0]));
    assert_agrees_with_the_oracle(&points(&[
        -3e11,
        -3e11 + 2.0,
        -3e11 + 3.0,
        0.0,
        5e11,
        5e11 + 4.0,
        5e11 + 5.0,
    ]));
}

#[test]
fn f32_points_are_solved_too() {
    let points = Points::new(vec![9.0_f32, 0.0, 10.0, 1.0, 11.0], 5, 1).unwrap();
    assert_eq!(optimum(points.view(), 2), 2.5);
}

#[test]
fn k_equal_to_n_costs_nothing() {
    let points = line(50, 5, 2, 1e9, 7);
    assert_eq!(optimum(points.view(), 50), 0.0);
}

#[test]
fn points_in_more_than_one_dimension_are_refused() {
    let points = Points::new(vec![0.0, 1.0, 2.0, 3.0], 2, 2).unwrap();
    let instance = Instance::new(points.view(), 1).unwrap();
    assert_eq!(
        solve(&instance, Limits::default()),
        Err(KMeans1dError::NotOneDimensional { dimension: 2 })
    );
}

#[test]
fn points_too_far_apart_are_a_range_error() {
    let points = points(&[-f64::MAX, f64::MAX, -f64::MAX]);
    let instance = Instance::new(points.view(), 2).unwrap();
    assert_eq!(
        solve(&instance, Limits::default()),
        Err(KMeans1dError::NumericRange(NumericRangeError))
    );
}

#[test]
fn an_expired_time_limit_gives_an_unknown_outcome() {
    let points = line(20, 4, 2, 0.0, 1);
    let instance = Instance::new(points.view(), 3).unwrap();
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    assert_eq!(
        solve(&instance, expired).unwrap().outcome,
        Outcome::Unknown { bound: None }
    );
}

#[test]
fn a_node_limit_counts_the_rows_after_the_first() {
    let points = line(20, 4, 2, 0.0, 1);
    let instance = Instance::new(points.view(), 3).unwrap();
    let nodes = |nodes| Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };

    let unlimited = solve(&instance, Limits::default()).unwrap();
    assert_eq!(unlimited.statistics.nodes, 2);

    // Two rows after the first finish three clusters.
    let capped = solve(&instance, nodes(2)).unwrap();
    assert_eq!(capped.outcome, unlimited.outcome);
    assert_eq!(capped.statistics.nodes, 2);

    let short = solve(&instance, nodes(1)).unwrap();
    assert_eq!(short.outcome, Outcome::Unknown { bound: None });
    assert_eq!(short.statistics.nodes, 1);

    let zero = solve(&instance, nodes(0)).unwrap();
    assert_eq!(zero.outcome, Outcome::Unknown { bound: None });
    assert_eq!(zero.statistics.nodes, 0);

    // One cluster needs no row after the first, so a zero budget still solves it.
    let single = Instance::new(points.view(), 1).unwrap();
    assert!(matches!(
        solve(&single, nodes(0)).unwrap().outcome,
        Outcome::Optimal { .. }
    ));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn permuting_the_points_keeps_the_optimum(
        count in 1_usize..=60,
        clusters in 1_usize..=8,
        offset in prop_oneof![Just(0.0), Just(1e9), Just(-1e12)],
        seed: u64,
        salt: u64,
    ) {
        let clusters = clusters.min(count);
        let generated = line(count, 4, 3, offset, seed);
        let values = generated.view().coordinates();
        let permuted: Vec<f64> = shuffled(count, salt).into_iter().map(|point| values[point]).collect();
        let permuted = Points::new(permuted, count, 1).unwrap();
        let original = optimum(generated.view(), clusters);
        let renamed = optimum(permuted.view(), clusters);
        // The checker sums in point order, so permuting the points can change the last
        // bits of the SSE, which near 1e12 are a few millionths.
        prop_assert!((original - renamed).abs() <= 1e-9 * original.max(1.0) + 1e-6);
    }

    #[test]
    fn the_optimum_never_rises_with_k(
        count in 2_usize..=60,
        offset in prop_oneof![Just(0.0), Just(1e9), Just(-1e12)],
        seed: u64,
    ) {
        let generated = line(count, 5, 4, offset, seed);
        let optima: Vec<f64> = (1..=count).map(|clusters| optimum(generated.view(), clusters)).collect();
        for (fewer, more) in optima.iter().zip(&optima[1..]) {
            prop_assert!(more <= &(fewer + 1e-9 * fewer.max(1.0) + 1e-6), "{optima:?}");
        }
    }
}
