//! Lloyd's algorithm against the oracle, on repeated coordinates, under its iteration
//! cap and time limit, and at the edge of the numeric range.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_clustering::brute_force;
use campion_clustering::generators::{GaussianMixture, gaussian_mixture, uniform_points};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{Clustering, Instance, NumericRangeError};
use campion_clustering::lloyd::{Options, solve};
use campion_clustering::{Coordinate, Points};
use campion_core::{Limits, Report, SolutionChecker, Status};
use campion_testkit::{assert_claims_hold, proven_optimum};

const SEEDINGS: [Seeding; 3] = [Seeding::Uniform, Seeding::KMeansPlusPlus, Seeding::GreedyKMeansPlusPlus];

fn options(seeding: Seeding, seed: u64) -> Options {
    Options {
        seeding,
        seed,
        ..Options::default()
    }
}

fn oracle_optimum<T: Coordinate>(instance: &Instance<'_, T>) -> f64 {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    proven_optimum(instance, &report.outcome).unwrap()
}

/// Asserts that the report is a checker-accepted feasible clustering with no empty
/// cluster, and returns the clustering.
fn accepted<'r, T: Coordinate>(
    instance: &Instance<'_, T>,
    report: &'r Report<f64, Clustering<T>>,
) -> &'r Clustering<T> {
    assert_eq!(report.outcome.status(), Status::Feasible);
    let solution = report.outcome.solution().unwrap();
    instance.check(solution).unwrap();
    let clustering = solution.assignment();
    for cluster in 0..instance.clusters() {
        assert!(clustering.labels.contains(&cluster), "cluster {cluster} is empty");
    }
    clustering
}

fn never_below_the_oracle<T: Coordinate>() {
    for points in [3, 5, 8] {
        for clusters in 1..=points.min(4) {
            for seed in 0..4 {
                let generated = uniform_points::<T>(points, 2, -5.0..5.0, seed).unwrap();
                let instance = Instance::new(generated.view(), clusters).unwrap();
                let optimum = oracle_optimum(&instance);
                for seeding in SEEDINGS {
                    let report = solve(&instance, options(seeding, seed), Limits::default()).unwrap();
                    accepted(&instance, &report);
                    assert_claims_hold(&instance, &report.outcome, Some(optimum));
                }
            }
        }
    }
}

#[test]
fn lloyd_is_never_below_the_oracle_in_f32() {
    never_below_the_oracle::<f32>();
}

#[test]
fn lloyd_is_never_below_the_oracle_in_f64() {
    never_below_the_oracle::<f64>();
}

#[test]
fn lloyd_reaches_the_optimum_of_well_separated_mixtures() {
    for seed in 0..10 {
        let mixture = GaussianMixture {
            points: 9,
            dimension: 2,
            clusters: 3,
            centre_range: 100.0,
            deviation: 1.0,
            seed,
        };
        let points = gaussian_mixture::<f64>(&mixture).unwrap();
        let instance = Instance::new(points.view(), 3).unwrap();
        let report = solve(&instance, Options::default(), Limits::default()).unwrap();
        let cost = report.outcome.solution().unwrap().cost();
        assert_eq!(cost, oracle_optimum(&instance), "seed {seed}");
    }
}

#[test]
fn identical_points_end_after_one_repair() {
    let points = Points::new(vec![3.0_f32; 4], 4, 1).unwrap();
    let instance = Instance::new(points.view(), 3).unwrap();
    for seeding in SEEDINGS {
        let uncapped = Options {
            max_iterations: None,
            ..options(seeding, 1)
        };
        let report = solve(&instance, uncapped, Limits::default()).unwrap();
        let clustering = accepted(&instance, &report);
        // Every point first takes centroid 0. Empty cluster 1 then takes point 0, the
        // lowest of the tied farthest points, and cluster 2 takes point 1. Nothing moves
        // in the second step.
        assert_eq!(clustering.labels, [1, 2, 0, 0]);
        assert_eq!(report.outcome.solution().unwrap().cost(), 0.0);
        assert_eq!(report.statistics.nodes, 1);
    }
}

#[test]
fn repeated_coordinates_terminate_without_a_cap() {
    let points = Points::new(vec![0.0, 0.0, 0.0, 0.0, 5.0, 5.0, 9.0, 9.0, 9.0], 9, 1).unwrap();
    for clusters in 2..=5 {
        let instance = Instance::new(points.view(), clusters).unwrap();
        for seeding in SEEDINGS {
            for seed in 0..20 {
                let uncapped = Options {
                    max_iterations: None,
                    ..options(seeding, seed)
                };
                let report = solve(&instance, uncapped, Limits::default()).unwrap();
                accepted(&instance, &report);
            }
        }
    }
}

#[test]
fn a_cap_or_an_expired_limit_stops_with_a_feasible_clustering() {
    // Enough points for several chunks of the assignment step.
    let points = uniform_points::<f64>(2500, 3, 0.0..1.0, 9).unwrap();
    let instance = Instance::new(points.view(), 8).unwrap();
    let capped = Options {
        max_iterations: NonZeroU32::new(1),
        ..Options::default()
    };
    let report = solve(&instance, capped, Limits::default()).unwrap();
    accepted(&instance, &report);
    assert_eq!(report.statistics.nodes, 1);

    let mut limits = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let one = solve(&instance, Options::default(), limits).unwrap();
    assert_eq!(one.outcome, report.outcome);
    assert_eq!(one.statistics.nodes, 1);

    limits.nodes = Some(0);
    let zero = solve(&instance, Options::default(), limits).unwrap();
    assert_eq!(zero.outcome.status(), Status::Unknown);
    assert_eq!(zero.statistics.nodes, 0);

    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let report = solve(&instance, Options::default(), expired).unwrap();
    accepted(&instance, &report);
    assert_eq!(report.statistics.nodes, 1);
}

/// Solves every k on `coordinates` with every seeding, and asserts each result is
/// accepted or a range error. Returns whether any was a range error.
fn solve_extremes<T: Coordinate>(coordinates: Vec<T>) -> bool {
    let count = coordinates.len();
    let points = Points::new(coordinates, count, 1).unwrap();
    let mut any_range_error = false;
    for clusters in 1..=count {
        let instance = Instance::new(points.view(), clusters).unwrap();
        for seeding in SEEDINGS {
            match solve(&instance, options(seeding, 0), Limits::default()) {
                Ok(report) => _ = accepted(&instance, &report),
                Err(NumericRangeError) => any_range_error = true,
            }
        }
    }
    any_range_error
}

#[test]
fn extreme_coordinates_give_a_result_or_a_range_error() {
    // Squared distances overflow f32.
    assert!(solve_extremes(vec![-3e38_f32, 3e38, -3e38, 2e38]));
    assert!(solve_extremes(vec![f32::MAX, -f32::MAX, 0.0]));
    // Squared distances overflow f64.
    assert!(solve_extremes(vec![-1e200, 1e200, 0.0, 1.0]));
    // Each squared distance to the mean is finite, but their sum is not.
    assert!(solve_extremes(vec![-1e154, 1e154, -1e154, 1e154]));
    // Cluster sums overflow f64.
    assert!(solve_extremes(vec![f64::MAX, f64::MAX, -f64::MAX]));
    // Large values close together stay in range.
    assert!(!solve_extremes(vec![1e300, 1e300, 1e300]));
}
