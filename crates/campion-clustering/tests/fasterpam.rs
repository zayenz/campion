//! FasterPAM against the k-medoids oracle on generated matrices, its local optimality,
//! its limits and its determinism.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_clustering::brute_force::solve_kmedoids;
use campion_clustering::fasterpam::{self, Options};
use campion_clustering::generators::{random_dissimilarity, uniform_points};
use campion_clustering::kmedoids::{Clustering, Initialisation, Instance, initial_medoids};
use campion_clustering::{Dissimilarity, Distance};
use campion_core::{Cost, Limits, Outcome, Solution, SolutionChecker};
use campion_testkit::proven_optimum;

const INITIALISATIONS: [Initialisation; 2] = [Initialisation::Build, Initialisation::Random];

/// Runs FasterPAM without a pass cap or limits.
fn uncapped(initialisation: Initialisation, seed: u64) -> Options {
    Options {
        initialisation,
        seed,
        max_iterations: None,
    }
}

/// Returns FasterPAM's solution, which the outcome must report as feasible.
fn feasible<C: Cost + Copy>(instance: &Instance<'_, C>, options: Options, limits: Limits) -> Solution<C, Clustering> {
    let Outcome::Feasible { solution, bound: None } = fasterpam::solve(instance, options, limits).outcome else {
        panic!("FasterPAM reported another outcome than feasible without a bound");
    };
    solution
}

/// Asserts that FasterPAM, with each initialisation and a few seeds, gives a clustering
/// that the checker accepts and that is never below the oracle's optimum.
fn assert_never_below_the_optimum<C: Cost + Copy>(matrix: &Dissimilarity<C>) {
    for clusters in 1..=matrix.object_count() {
        let instance = Instance::new(matrix, clusters).unwrap();
        let oracle = solve_kmedoids(&instance, Limits::default()).unwrap();
        let optimum = proven_optimum(&instance, &oracle.outcome).unwrap();
        for initialisation in INITIALISATIONS {
            for seed in 0..3 {
                let options = Options {
                    initialisation,
                    seed,
                    ..Options::default()
                };
                let solution = feasible(&instance, options, Limits::default());
                assert_eq!(instance.check(&solution), Ok(()));
                assert!(
                    solution.cost() >= optimum,
                    "{:?} is below the optimum {optimum:?} with k = {clusters}",
                    solution.cost()
                );
            }
        }
    }
}

/// Returns the cost of `medoids` with each object at its nearest medoid, computed apart
/// from the crate.
fn nearest_medoid_cost<C: Cost + Copy>(matrix: &Dissimilarity<C>, medoids: &[usize]) -> C {
    (0..matrix.object_count()).fold(C::ZERO, |sum, object| {
        let nearest =
            medoids
                .iter()
                .map(|&medoid| matrix.dissimilarity(object, medoid))
                .fold(
                    C::INFINITY,
                    |least, distance| if distance < least { distance } else { least },
                );
        sum.plus(nearest)
    })
}

/// Asserts that no swap of one medoid with one other object lowers the cost of an
/// uncapped run, from each initialisation. The matrix's costs must add up exactly.
fn assert_no_swap_improves<C: Cost + Copy>(matrix: &Dissimilarity<C>, clusters: usize) {
    let instance = Instance::new(matrix, clusters).unwrap();
    for initialisation in INITIALISATIONS {
        for seed in 0..3 {
            let solution = feasible(&instance, uncapped(initialisation, seed), Limits::default());
            let medoids = &solution.assignment().medoids;
            for position in 0..clusters {
                for object in (0..matrix.object_count()).filter(|object| !medoids.contains(object)) {
                    let mut swapped = medoids.clone();
                    swapped[position] = object;
                    assert!(
                        nearest_medoid_cost(matrix, &swapped) >= solution.cost(),
                        "swapping object {object} into position {position} of {medoids:?} improves it"
                    );
                }
            }
        }
    }
}

/// The matrix of `matrix` with each entry as an `f64`, which holds them exactly.
fn as_f64(matrix: &Dissimilarity<i64>) -> Dissimilarity<f64> {
    let objects = matrix.object_count();
    let entries: Vec<f64> = (0..objects * objects)
        .map(|index| matrix.dissimilarity(index / objects, index % objects) as f64)
        .collect();
    Dissimilarity::from_square(&entries, objects).unwrap()
}

#[test]
fn fasterpam_is_never_below_the_optimum_of_i64_matrices() {
    for objects in 1..=8 {
        for seed in 0..4 {
            assert_never_below_the_optimum(&random_dissimilarity(objects, 100, seed).unwrap());
        }
    }
}

#[test]
fn fasterpam_is_never_below_the_optimum_of_f64_matrices() {
    for objects in 1..=8 {
        for seed in 0..4 {
            let points = uniform_points::<f64>(objects, 2, -10.0..10.0, seed).unwrap();
            assert_never_below_the_optimum(&Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap());
        }
    }
}

#[test]
fn no_single_swap_improves_an_uncapped_result() {
    for (objects, clusters) in [(12, 2), (15, 3), (20, 5), (30, 7)] {
        for seed in 0..3 {
            let matrix = random_dissimilarity(objects, 1000, seed).unwrap();
            assert_no_swap_improves(&matrix, clusters);
            assert_no_swap_improves(&as_f64(&matrix), clusters);
        }
    }
}

#[test]
fn an_expired_time_limit_returns_the_initial_medoids() {
    let matrix = random_dissimilarity(10, 50, 7).unwrap();
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    for clusters in [1, 3] {
        let instance = Instance::new(&matrix, clusters).unwrap();
        for initialisation in INITIALISATIONS {
            let options = Options {
                initialisation,
                seed: 5,
                ..Options::default()
            };
            let report = fasterpam::solve(&instance, options, expired);
            assert_eq!(report.statistics.nodes, 0);
            let Outcome::Feasible { solution, .. } = report.outcome else {
                panic!("an expired limit gave {:?}", report.outcome.status());
            };
            assert_eq!(instance.check(&solution), Ok(()));
            assert_eq!(
                solution.assignment().medoids,
                initial_medoids(&instance, initialisation, 5)
            );
        }
    }
}

#[test]
fn a_node_limit_caps_the_passes() {
    let matrix = random_dissimilarity(40, 1000, 11).unwrap();
    let instance = Instance::new(&matrix, 6).unwrap();
    let options = Options {
        initialisation: Initialisation::Random,
        seed: 2,
        max_iterations: NonZeroU32::new(100),
    };
    let nodes = |nodes| Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };
    let unlimited = fasterpam::solve(&instance, options, Limits::default());
    assert!(unlimited.statistics.nodes > 1, "the run needs more than one pass");

    // The node limit is tighter than the cap of 100 passes, so it applies.
    let capped = fasterpam::solve(&instance, options, nodes(1));
    assert_eq!(capped.statistics.nodes, 1);
    let Outcome::Feasible { solution, .. } = capped.outcome else {
        panic!("a node limit gave {:?}", capped.outcome.status());
    };
    assert_eq!(instance.check(&solution), Ok(()));

    // A zero budget runs no pass and returns the initial medoids.
    let zero = fasterpam::solve(&instance, options, nodes(0));
    assert_eq!(zero.statistics.nodes, 0);
    let Outcome::Feasible { solution, .. } = zero.outcome else {
        panic!("a zero budget gave {:?}", zero.outcome.status());
    };
    assert_eq!(
        solution.assignment().medoids,
        initial_medoids(&instance, Initialisation::Random, 2)
    );
}

#[test]
fn a_seed_repeats_the_result_and_its_passes() {
    let matrix = random_dissimilarity(40, 1000, 11).unwrap();
    let instance = Instance::new(&matrix, 6).unwrap();
    for seed in 0..5 {
        let options = Options {
            initialisation: Initialisation::Random,
            seed,
            ..Options::default()
        };
        let first = fasterpam::solve(&instance, options, Limits::default());
        let second = fasterpam::solve(&instance, options, Limits::default());
        assert_eq!(first.outcome, second.outcome);
        assert_eq!(first.statistics.nodes, second.statistics.nodes);
    }
}
