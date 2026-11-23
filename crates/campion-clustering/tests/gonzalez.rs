//! Gonzalez's traversal against the k-center oracle on generated metric matrices, its
//! certified bound, matrices that certify nothing, and its start.

use campion_clustering::brute_force::solve_kcenter;
use campion_clustering::generators::{random_dissimilarity, uniform_points};
use campion_clustering::gonzalez::{self, Options, Start, StartOutOfRange};
use campion_clustering::kcenter::{Clustering, HalfUp, Instance, Separation};
use campion_clustering::{Dissimilarity, Distance, Points};
use campion_core::{Bound, Limits, Outcome, Solution, SolutionChecker};
use campion_testkit::proven_optimum;

type Feasible<C> = (Solution<C, Clustering>, Option<Bound<C, Separation<C>>>);

/// Returns the traversal's solution and bound, which the outcome must report as feasible.
fn feasible<C: HalfUp>(instance: &Instance<'_, C>, options: Options) -> Feasible<C> {
    let Outcome::Feasible { solution, bound } = gonzalez::solve(instance, options).unwrap().outcome else {
        panic!("the traversal reported another outcome than feasible");
    };
    (solution, bound)
}

/// Returns the least metric below a random `i64` matrix: its shortest paths, computed
/// apart from the crate.
fn metric_closure(objects: usize, seed: u64) -> Dissimilarity<i64> {
    let random = random_dissimilarity(objects, 100, seed).unwrap();
    let mut distances: Vec<i64> = (0..objects * objects)
        .map(|index| random.dissimilarity(index / objects, index % objects))
        .collect();
    for via in 0..objects {
        for from in 0..objects {
            for to in 0..objects {
                let through = distances[from * objects + via] + distances[via * objects + to];
                if through < distances[from * objects + to] {
                    distances[from * objects + to] = through;
                }
            }
        }
    }
    Dissimilarity::from_square(&distances, objects)
        .unwrap()
        .declare_metric()
}

/// Asserts that, for every k and a few starts, the checker accepts the traversal's
/// clustering, its radius is at most twice the oracle's optimum, and its bound passes
/// the bound checker and never exceeds the optimum. Only k = n goes without a bound.
fn assert_within_twice_the_optimum<C: HalfUp>(matrix: &Dissimilarity<C>) {
    let objects = matrix.object_count();
    for clusters in 1..=objects {
        let instance = Instance::new(matrix, clusters).unwrap();
        let oracle = solve_kcenter(&instance, Limits::default()).unwrap();
        let optimum = proven_optimum(&instance, &oracle.outcome).unwrap();
        let starts = [Start::Object(0), Start::Object(objects - 1), Start::Random { seed: 3 }];
        for start in starts {
            let (solution, bound) = feasible(&instance, Options { start });
            assert_eq!(instance.check(&solution), Ok(()));
            assert!(
                solution.cost() <= optimum.plus(optimum),
                "{:?} is above twice the optimum {optimum:?} with k = {clusters}",
                solution.cost()
            );
            let Some(bound) = bound else {
                assert_eq!(clusters, objects, "a metric got no bound with k < n");
                assert_eq!(solution.cost(), C::ZERO);
                continue;
            };
            assert_eq!(instance.check_bound(&bound), Ok(()));
            assert_eq!(bound.witness.distance, solution.cost());
            assert!(
                bound.value <= optimum,
                "the bound {:?} exceeds the optimum {optimum:?} with k = {clusters}",
                bound.value
            );
        }
    }
}

#[test]
fn integer_metrics_are_within_twice_the_optimum_and_bounded_below_it() {
    for objects in 1..=8 {
        for seed in 0..4 {
            assert_within_twice_the_optimum(&metric_closure(objects, seed));
        }
    }
}

#[test]
fn euclidean_distances_are_within_twice_the_optimum_and_bounded_below_it() {
    for objects in 1..=8 {
        for seed in 0..4 {
            let points: Points<f64> = uniform_points(objects, 2, 0.0..100.0, seed).unwrap();
            let matrix = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
            assert_within_twice_the_optimum(&matrix);
        }
    }
}

#[test]
fn the_traversal_picks_the_farthest_object_and_certifies_the_next() {
    // Objects at 0, 1, 2, 10 and 11 on a line.
    #[rustfmt::skip]
    let entries = [
        0, 1, 2, 10, 11,
        1, 0, 1, 9, 10,
        2, 1, 0, 8, 9,
        10, 9, 8, 0, 1,
        11, 10, 9, 1, 0,
    ];
    let matrix = Dissimilarity::from_square(&entries, 5).unwrap().declare_metric();
    let instance = Instance::new(&matrix, 2).unwrap();
    let report = gonzalez::solve(&instance, Options::default()).unwrap();

    assert_eq!(report.statistics.nodes, 2);
    let (solution, bound) = feasible(&instance, Options::default());
    assert_eq!(solution.assignment().centres, [0, 4]);
    assert_eq!(solution.assignment().labels, [0, 0, 0, 1, 1]);
    assert_eq!(solution.cost(), 2);
    // Object 2 is next, 2 from object 0, so the optimum is at least 1.
    let bound = bound.unwrap();
    assert_eq!(bound.witness.objects, [0, 4, 2]);
    assert_eq!(bound.witness.distance, 2);
    assert_eq!(bound.value, 1);
}

#[test]
fn all_objects_as_centres_have_radius_zero_and_no_bound() {
    let matrix = metric_closure(4, 1);
    let instance = Instance::new(&matrix, 4).unwrap();
    let (solution, bound) = feasible(&instance, Options::default());
    assert_eq!(solution.cost(), 0);
    assert_eq!(bound, None);
}

#[test]
fn a_matrix_that_breaks_the_triangle_inequality_gets_no_bound() {
    // d(0, 1) = 1 and d(1, 2) = 1, but d(0, 2) = 100.
    let matrix = Dissimilarity::from_square(&[0, 1, 100, 1, 0, 1, 100, 1, 0], 3).unwrap();
    let instance = Instance::new(&matrix, 1).unwrap();
    let (solution, bound) = feasible(&instance, Options::default());
    assert_eq!(solution.cost(), 100);
    assert_eq!(bound, None);
}

#[test]
fn rounded_euclidean_distances_get_no_bound() {
    // The points 0, 1.4 and 2.8 round to distances 1, 1 and 3.
    let points = Points::new(vec![0.0, 1.4, 2.8], 3, 1).unwrap();
    let matrix = Dissimilarity::from_points_rounded(points.view(), Distance::Euclidean).unwrap();
    for clusters in 1..=2 {
        let instance = Instance::new(&matrix, clusters).unwrap();
        let (solution, bound) = feasible(&instance, Options::default());
        assert_eq!(instance.check(&solution), Ok(()));
        assert_eq!(bound, None, "k = {clusters}");
    }
}

#[test]
fn a_random_start_repeats_for_a_seed_and_a_start_must_be_an_object() {
    let matrix = metric_closure(8, 2);
    let instance = Instance::new(&matrix, 3).unwrap();
    let random = Options {
        start: Start::Random { seed: 11 },
    };
    assert_eq!(feasible(&instance, random), feasible(&instance, random));

    let first_centres: Vec<usize> = (0..8)
        .map(|seed| {
            let options = Options {
                start: Start::Random { seed },
            };
            feasible(&instance, options).0.assignment().centres[0]
        })
        .collect();
    assert!(first_centres.iter().any(|&centre| centre != first_centres[0]));

    let given = Options {
        start: Start::Object(5),
    };
    assert_eq!(feasible(&instance, given).0.assignment().centres[0], 5);

    let outside = Options {
        start: Start::Object(8),
    };
    assert_eq!(
        gonzalez::solve(&instance, outside).unwrap_err(),
        StartOutOfRange { object: 8, objects: 8 }
    );
}
