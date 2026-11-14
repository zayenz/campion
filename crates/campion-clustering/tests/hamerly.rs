//! Hamerly's algorithm against Lloyd's, iterate by iterate, and under its iteration cap
//! and time limit.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_clustering::generators::{GaussianMixture, gaussian_mixture, uniform_points};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{Clustering, Instance};
use campion_clustering::{Coordinate, Points, hamerly, lloyd};
use campion_core::{Limits, Report, SolutionChecker, Status};

const SEEDINGS: [Seeding; 3] = [Seeding::Uniform, Seeding::KMeansPlusPlus, Seeding::GreedyKMeansPlusPlus];

fn capped(seeding: Seeding, seed: u64, cap: u32) -> lloyd::Options {
    lloyd::Options {
        seeding,
        seed,
        max_iterations: NonZeroU32::new(cap),
    }
}

/// Asserts that Hamerly reports what Lloyd reports after every iteration, until Lloyd
/// stops of its own accord, for every seeding and seeds `0..seeds`.
fn assert_same_iterates<T: Coordinate>(instance: &Instance<'_, T>, seeds: u64) {
    for seeding in SEEDINGS {
        for seed in 0..seeds {
            for cap in 1.. {
                let options = capped(seeding, seed, cap);
                let lloyd = lloyd::solve(instance, options, Limits::default()).unwrap();
                let hamerly = hamerly::solve(instance, options, Limits::default()).unwrap();
                assert_eq!(hamerly.outcome, lloyd.outcome, "{seeding} seed {seed} iteration {cap}");
                assert_eq!(hamerly.statistics.nodes, lloyd.statistics.nodes);
                if lloyd.statistics.nodes < u64::from(cap) {
                    break;
                }
            }
        }
    }
}

fn overlapping_mixture<T: Coordinate>(seed: u64) -> Points<T> {
    let mixture = GaussianMixture {
        points: 300,
        dimension: 3,
        clusters: 16,
        centre_range: 50.0,
        deviation: 8.0,
        seed,
    };
    gaussian_mixture(&mixture).unwrap()
}

fn same_iterates_on_generated_points<T: Coordinate>() {
    for seed in 0..2 {
        let mixture = overlapping_mixture::<T>(seed);
        assert_same_iterates(&Instance::new(mixture.view(), 16).unwrap(), 2);
        let uniform = uniform_points::<T>(300, 2, -1.0..1.0, seed).unwrap();
        assert_same_iterates(&Instance::new(uniform.view(), 7).unwrap(), 2);
    }
}

#[test]
fn hamerly_follows_lloyd_in_f32() {
    same_iterates_on_generated_points::<f32>();
}

#[test]
fn hamerly_follows_lloyd_in_f64() {
    same_iterates_on_generated_points::<f64>();
}

#[test]
fn hamerly_follows_lloyd_through_empty_cluster_repairs() {
    let identical = Points::new(vec![3.0_f32; 4], 4, 1).unwrap();
    assert_same_iterates(&Instance::new(identical.view(), 3).unwrap(), 4);
    let repeated = Points::new(vec![0.0, 0.0, 0.0, 0.0, 5.0, 5.0, 9.0, 9.0, 9.0], 9, 1).unwrap();
    for clusters in 2..=5 {
        assert_same_iterates(&Instance::new(repeated.view(), clusters).unwrap(), 10);
    }
}

#[test]
fn hamerly_follows_lloyd_with_a_single_cluster() {
    let points = uniform_points::<f64>(50, 3, 0.0..1.0, 4).unwrap();
    assert_same_iterates(&Instance::new(points.view(), 1).unwrap(), 2);
}

/// Asserts that the report is a checker-accepted feasible clustering after one
/// iteration.
fn assert_stopped_after_one_iteration<T: Coordinate>(instance: &Instance<'_, T>, report: &Report<f64, Clustering<T>>) {
    assert_eq!(report.outcome.status(), Status::Feasible);
    instance.check(report.outcome.solution().unwrap()).unwrap();
    assert_eq!(report.statistics.nodes, 1);
}

#[test]
fn a_cap_or_an_expired_limit_stops_with_a_feasible_clustering() {
    let points = uniform_points::<f64>(2500, 3, 0.0..1.0, 9).unwrap();
    let instance = Instance::new(points.view(), 8).unwrap();
    let report = hamerly::solve(
        &instance,
        capped(Seeding::GreedyKMeansPlusPlus, 0, 1),
        Limits::default(),
    )
    .unwrap();
    assert_stopped_after_one_iteration(&instance, &report);

    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let report = hamerly::solve(&instance, hamerly::Options::default(), expired).unwrap();
    assert_stopped_after_one_iteration(&instance, &report);
}

#[test]
fn extreme_coordinates_give_lloyds_result_or_range_error() {
    let cases: [Vec<f64>; 4] = [
        vec![-1e200, 1e200, 0.0, 1.0],
        vec![-1e154, 1e154, -1e154, 1e154],
        vec![f64::MAX, f64::MAX, -f64::MAX],
        vec![1e300, 1e300, 1e300],
    ];
    for coordinates in cases {
        let count = coordinates.len();
        let points = Points::new(coordinates, count, 1).unwrap();
        for clusters in 1..=count {
            let instance = Instance::new(points.view(), clusters).unwrap();
            for seeding in SEEDINGS {
                let options = capped(seeding, 0, 300);
                let lloyd = lloyd::solve(&instance, options, Limits::default()).map(|report| report.outcome);
                let hamerly = hamerly::solve(&instance, options, Limits::default()).map(|report| report.outcome);
                assert_eq!(hamerly, lloyd);
            }
        }
    }
}
