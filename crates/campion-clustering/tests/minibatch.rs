//! Mini-batch k-means: its results for a seed, its stopping rules, and its SSE against
//! Lloyd's on a fixed corpus of Gaussian mixtures.

use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Duration;

use campion_clustering::generators::{GaussianMixture, gaussian_mixture, uniform_points};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{FinalPass, Instance};
use campion_clustering::minibatch::{self, Run, Training};
use campion_clustering::{Coordinate, Points, brute_force, lloyd};
use campion_core::{Limits, SolutionChecker, Status};

fn options(seed: u64, batch_size: usize, max_iterations: u32) -> minibatch::Options {
    minibatch::Options {
        seeding: Seeding::GreedyKMeansPlusPlus,
        seed,
        batch_size: NonZeroUsize::new(batch_size).unwrap(),
        max_iterations: NonZeroU32::new(max_iterations).unwrap(),
    }
}

/// Asserts that `run` is a feasible clustering of every point that the checker accepts,
/// after `batches` training batches of `batch_size` points.
fn assert_trained<T: Coordinate>(instance: &Instance<'_, T>, run: &Run<T>, batches: u64, batch_size: usize) {
    assert_eq!(run.report.outcome.status(), Status::Feasible);
    let solution = run.report.outcome.solution().unwrap();
    assert_eq!(solution.assignment().labels.len(), instance.points().point_count());
    assert_eq!(instance.check(solution), Ok(()));
    let rows = batches * batch_size as u64;
    assert_eq!(run.training, Training { batches, rows });
    assert_eq!(run.report.statistics.nodes, batches);
    assert_eq!(
        run.final_pass,
        FinalPass {
            rows: instance.points().point_count()
        }
    );
}

fn results_repeat_for_a_seed<T: Coordinate>() {
    let mixture = GaussianMixture {
        points: 2000,
        dimension: 3,
        clusters: 8,
        centre_range: 50.0,
        deviation: 5.0,
        seed: 2,
    };
    let points = gaussian_mixture::<T>(&mixture).unwrap();
    let instance = Instance::new(points.view(), 8).unwrap();
    for seed in 0..3 {
        let first = minibatch::solve(&instance, options(seed, 100, 50), Limits::default()).unwrap();
        let second = minibatch::solve(&instance, options(seed, 100, 50), Limits::default()).unwrap();
        assert_trained(&instance, &first, 50, 100);
        assert_eq!(first.report.outcome, second.report.outcome);
    }
    let first = minibatch::solve(&instance, options(0, 100, 50), Limits::default()).unwrap();
    let other = minibatch::solve(&instance, options(1, 100, 50), Limits::default()).unwrap();
    assert_ne!(first.report.outcome, other.report.outcome);
}

#[test]
fn a_seed_repeats_its_checked_result_in_f32() {
    results_repeat_for_a_seed::<f32>();
}

#[test]
fn a_seed_repeats_its_checked_result_in_f64() {
    results_repeat_for_a_seed::<f64>();
}

#[test]
fn no_result_beats_the_oracle() {
    for seed in 0..20 {
        let points = uniform_points::<f64>(8, 2, -1.0..1.0, seed).unwrap();
        for clusters in 1..=4 {
            let instance = Instance::new(points.view(), clusters).unwrap();
            let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
            let optimum = oracle.outcome.solution().unwrap().cost();
            let run = minibatch::solve(&instance, options(seed, 3, 10), Limits::default()).unwrap();
            assert_trained(&instance, &run, 10, 3);
            let cost = run.report.outcome.solution().unwrap().cost();
            assert!(
                cost >= optimum,
                "seed {seed}, k = {clusters}: {cost} is below {optimum}"
            );
        }
    }
}

#[test]
fn the_cost_is_the_sse_of_the_labels_not_of_the_trained_centroids() {
    // Two pairs, one around (0, 0.5) and one around (10, 10.5).
    let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    // One batch of one point moves one centroid onto that point, which is a seed or the
    // other point of its pair, so a trained centroid is a point and not a pair's mean.
    let run = minibatch::solve(&instance, options(1, 1, 1), Limits::default()).unwrap();
    assert_trained(&instance, &run, 1, 1);
    let clustering = run.report.outcome.solution().unwrap();
    assert_eq!(clustering.assignment().labels, [0, 0, 1, 1]);
    assert_eq!(clustering.cost(), 1.0);
    let centroids = &clustering.assignment().centroids;
    assert!(
        centroids
            .chunks(2)
            .all(|centroid| points.view().coordinates().chunks(2).any(|point| point == centroid))
    );
}

#[test]
fn a_cap_or_an_expired_limit_stops_with_every_point_labelled() {
    let points = uniform_points::<f64>(2500, 3, 0.0..1.0, 9).unwrap();
    let instance = Instance::new(points.view(), 8).unwrap();
    let capped = minibatch::solve(&instance, options(0, 64, 7), Limits::default()).unwrap();
    assert_trained(&instance, &capped, 7, 64);

    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let stopped = minibatch::solve(&instance, options(0, 64, 7), expired).unwrap();
    assert_trained(&instance, &stopped, 0, 64);
}

#[test]
fn a_node_limit_caps_the_training_batches() {
    let points = uniform_points::<f64>(2500, 3, 0.0..1.0, 9).unwrap();
    let instance = Instance::new(points.view(), 8).unwrap();
    let nodes = |nodes| Limits {
        nodes: Some(nodes),
        ..Limits::default()
    };

    // The tighter of the node limit and the iteration cap applies.
    let capped = minibatch::solve(&instance, options(0, 64, 7), nodes(3)).unwrap();
    assert_trained(&instance, &capped, 3, 64);
    let loose = minibatch::solve(&instance, options(0, 64, 7), nodes(50)).unwrap();
    assert_trained(&instance, &loose, 7, 64);

    // A zero budget trains no batch and labels from the seeds, as an expired time
    // limit does.
    let zero = minibatch::solve(&instance, options(0, 64, 7), nodes(0)).unwrap();
    assert_trained(&instance, &zero, 0, 64);
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let timed_out = minibatch::solve(&instance, options(0, 64, 7), expired).unwrap();
    assert_eq!(zero.report.outcome, timed_out.report.outcome);
}

/// One mixture of the corpus, and mini-batch's SSE relative to Lloyd's for each seed.
struct Measured {
    mixture: GaussianMixture,
    relative_sse: [f64; 3],
}

/// The batch size and iteration budget of the corpus runs, a fifth of an epoch per
/// batch on the smallest mixture.
const BATCH_SIZE: usize = 256;
const MAX_ITERATIONS: u32 = 100;

/// The corpus of `docs/algorithms/clustering-minibatch.md`, with what was measured.
///
/// Each mixture runs with greedy k-means++ seeding and seeds 0, 1 and 2, as mini-batch
/// with [`BATCH_SIZE`] and [`MAX_ITERATIONS`] and as Lloyd with its defaults, k the
/// mixture's clusters. The ratios are records of what this code does, rounded to six
/// decimals, not bounds that mini-batch k-means guarantees.
const CORPUS: [Measured; 3] = [
    Measured {
        mixture: GaussianMixture {
            points: 1280,
            dimension: 2,
            clusters: 4,
            centre_range: 100.0,
            deviation: 15.0,
            seed: 1,
        },
        relative_sse: [1.000016, 0.999904, 1.001386],
    },
    Measured {
        mixture: GaussianMixture {
            points: 5000,
            dimension: 4,
            clusters: 8,
            centre_range: 100.0,
            deviation: 20.0,
            seed: 2,
        },
        relative_sse: [1.000060, 1.002722, 1.000118],
    },
    Measured {
        mixture: GaussianMixture {
            points: 10000,
            dimension: 8,
            clusters: 16,
            centre_range: 100.0,
            deviation: 30.0,
            seed: 3,
        },
        relative_sse: [1.000199, 1.001287, 1.144175],
    },
];

#[test]
fn the_sse_relative_to_lloyd_on_the_corpus_is_as_recorded() {
    for Measured { mixture, relative_sse } in CORPUS {
        let points = gaussian_mixture::<f64>(&mixture).unwrap();
        let instance = Instance::new(points.view(), mixture.clusters).unwrap();
        for (seed, recorded) in (0..).zip(relative_sse) {
            let run =
                minibatch::solve(&instance, options(seed, BATCH_SIZE, MAX_ITERATIONS), Limits::default()).unwrap();
            let lloyd_options = lloyd::Options {
                seed,
                ..lloyd::Options::default()
            };
            let lloyd = lloyd::solve(&instance, lloyd_options, Limits::default()).unwrap();
            let ratio = run.report.outcome.solution().unwrap().cost() / lloyd.outcome.solution().unwrap().cost();
            assert!(
                (ratio - recorded).abs() < 1e-6,
                "{} points, seed {seed}: {ratio} is not the recorded {recorded}",
                mixture.points
            );
        }
    }
}
