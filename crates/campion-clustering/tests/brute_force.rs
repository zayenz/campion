//! The oracle `campion_clustering::brute_force`, on a hand-checked instance, on
//! generated ones, under permutation and under limits.

use std::collections::BTreeSet;
use std::time::Duration;

use campion_clustering::brute_force::{BruteForceError, MAX_POINTS, solve};
use campion_clustering::generators::uniform_points;
use campion_clustering::kmeans::{Instance, NumericRangeError};
use campion_clustering::{Points, PointsView};
use campion_core::{Limits, Outcome, Status};
use campion_testkit::{property_config, proven_optimum, shuffled};
use proptest::prelude::*;

fn optimum(points: PointsView<'_, f64>, clusters: usize) -> f64 {
    let instance = Instance::new(points, clusters).unwrap();
    let report = solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap()
}

#[test]
fn the_optimum_of_a_hand_checked_instance() {
    // (0, 0), (0, 2), (5, 0), (5, 2), (5, 4) in two clusters: x = 0 and x = 5, with
    // SSE 2 and 8. Splitting by y instead costs far more.
    let points = Points::new(vec![0.0, 0.0, 0.0, 2.0, 5.0, 0.0, 5.0, 2.0, 5.0, 4.0], 5, 2).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let report = solve(&instance, Limits::default()).unwrap();
    let Outcome::Optimal {
        solution: clustering, ..
    } = report.outcome
    else {
        panic!("a complete solve ended with {:?}", report.outcome.status())
    };
    assert_eq!(clustering.cost(), 10.0);
    assert_eq!(clustering.assignment().labels, [0, 0, 1, 1, 1]);
    assert_eq!(clustering.assignment().centroids, [0.0, 1.0, 5.0, 2.0]);
    // S(5, 2) = 15 partitions.
    assert_eq!(report.statistics.nodes, 15);
}

#[test]
fn every_partition_has_exactly_k_non_empty_clusters() {
    for points in 1..=7 {
        for clusters in 1..=points {
            let generated = uniform_points::<f64>(points, 2, -10.0..10.0, points as u64).unwrap();
            let instance = Instance::new(generated.view(), clusters).unwrap();
            let Outcome::Optimal {
                solution: clustering, ..
            } = solve(&instance, Limits::default()).unwrap().outcome
            else {
                panic!("a complete solve was not optimal");
            };
            let used: BTreeSet<usize> = clustering.assignment().labels.iter().copied().collect();
            assert_eq!(used, (0..clusters).collect());
        }
    }
}

#[test]
fn more_than_max_points_is_refused() {
    let points = Points::new(vec![0.0; MAX_POINTS + 1], MAX_POINTS + 1, 1).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    assert_eq!(
        solve(&instance, Limits::default()),
        Err(BruteForceError::TooManyPoints { points: MAX_POINTS + 1 })
    );
}

#[test]
fn limits_stop_the_search_with_what_it_has() {
    let points = uniform_points::<f32>(6, 2, 0.0..1.0, 3).unwrap();
    let instance = Instance::new(points.view(), 3).unwrap();
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    assert_eq!(
        solve(&instance, expired).unwrap().outcome,
        Outcome::Unknown { bound: None }
    );
    let one_node = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let report = solve(&instance, one_node).unwrap();
    assert_eq!(report.outcome.status(), Status::Feasible);
    assert_eq!(report.statistics.nodes, 1);
}

#[test]
fn an_instance_with_no_finite_sse_is_a_range_error() {
    let points = Points::new(vec![-f64::MAX, f64::MAX, -f64::MAX], 3, 1).unwrap();
    let instance = Instance::new(points.view(), 1).unwrap();
    assert_eq!(
        solve(&instance, Limits::default()),
        Err(BruteForceError::NumericRange(NumericRangeError))
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn permuting_the_points_keeps_the_optimum(
        points in 1_usize..=7,
        dimension in 1_usize..=2,
        clusters in 1_usize..=7,
        seed: u64,
        salt: u64,
    ) {
        let clusters = clusters.min(points);
        let generated = uniform_points::<f64>(points, dimension, -100.0..100.0, seed).unwrap();
        let coordinates = generated.view().coordinates();
        let permuted: Vec<f64> = shuffled(points, salt)
            .into_iter()
            .flat_map(|point| &coordinates[point * dimension..(point + 1) * dimension])
            .copied()
            .collect();
        let permuted = Points::new(permuted, points, dimension).unwrap();
        let original = optimum(generated.view(), clusters);
        let renamed = optimum(permuted.view(), clusters);
        // The sums run in point order, so permuting the points can change the last bits.
        prop_assert!((original - renamed).abs() <= 1e-9 * original.max(1.0));
    }
}
