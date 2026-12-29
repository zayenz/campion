//! e-means: its option checks, its stopping rules, revival by dimension, its cost
//! against the oracle's optimum, and its SSE against Lloyd's on a fixed corpus of Gaussian
//! mixtures.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_clustering::e_means::{self, BatchSize, Epochs, OptionsError, PeakStep, Training};
use campion_clustering::generators::{GaussianMixture, gaussian_mixture, uniform_points};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{FinalPass, Instance};
use campion_clustering::{Points, brute_force, lloyd};
use campion_core::{Limits, SolutionChecker, Status};

fn options(seed: u64, epochs: f64, batch_size: usize, peak_step: f64) -> e_means::Options {
    e_means::Options {
        seeding: Seeding::Uniform,
        seed,
        epochs: Epochs::new(epochs).unwrap(),
        batch_size: Some(BatchSize::new(batch_size).unwrap()),
        peak_step: Some(PeakStep::new(peak_step).unwrap()),
    }
}

#[test]
fn options_out_of_range_are_typed_errors() {
    for epochs in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let error = Epochs::new(epochs).unwrap_err();
        assert!(matches!(error, OptionsError::Epochs { .. }), "{epochs}: {error}");
    }
    assert_eq!(BatchSize::new(0), Err(OptionsError::ZeroBatchSize));
    for peak_step in [0.0, -0.5, 1.5, f64::NAN, f64::NEG_INFINITY] {
        let error = PeakStep::new(peak_step).unwrap_err();
        assert!(matches!(error, OptionsError::PeakStep { .. }), "{peak_step}: {error}");
    }
    assert_eq!(
        PeakStep::new(1.5).unwrap_err().to_string(),
        "the peak step 1.5 is not a finite number in (0, 1]"
    );

    assert_eq!(Epochs::new(0.25).map(Epochs::get), Ok(0.25));
    assert_eq!(BatchSize::new(1).map(BatchSize::get), Ok(1));
    assert_eq!(PeakStep::new(1.0).map(PeakStep::get), Ok(1.0));
}

#[test]
fn an_expired_limit_trains_no_batch_and_labels_every_point() {
    let points = gaussian_mixture::<f64>(&GaussianMixture {
        points: 500,
        dimension: 3,
        clusters: 4,
        centre_range: 50.0,
        deviation: 5.0,
        seed: 4,
    })
    .unwrap();
    let instance = Instance::new(points.view(), 4).unwrap();
    let expired = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };

    let run = e_means::solve(&instance, options(0, 2.0, 64, 0.5), expired).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Feasible);
    let clustering = run.report.outcome.solution().unwrap();
    assert_eq!(clustering.assignment().labels.len(), 500);
    assert_eq!(instance.check(clustering), Ok(()));
    assert_eq!(run.schedule.batches, 16);
    assert_eq!(run.training, Training::default());
    assert_eq!(run.report.statistics.nodes, 0);
    assert_eq!(run.final_pass, FinalPass { rows: 500 });
}

#[test]
fn a_node_limit_in_the_closing_pass_stops_training_and_labels_every_point() {
    // Eight points in three dimensions, two epochs in batches of 3: passes of ⌈8/3⌉
    // = 3 batches each, so the closing pass starts with the fourth batch.
    let coordinates = vec![
        0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, //
        9.0, 9.0, 9.0, 10.0, 9.0, 9.0, 9.0, 10.0, 9.0, 10.0, 10.0, 9.0,
    ];
    let points = Points::new(coordinates, 8, 3).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    // Stop before the fifth batch, after one batch of the closing pass.
    let limits = Limits {
        nodes: Some(4),
        ..Limits::default()
    };

    let run = e_means::solve(&instance, options(3, 2.0, 3, 0.5), limits).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Feasible);
    let clustering = run.report.outcome.solution().unwrap();
    assert_eq!(clustering.assignment().labels.len(), 8);
    assert_eq!(instance.check(clustering), Ok(()));
    assert_eq!(run.schedule.batches, 6);
    assert_eq!(
        run.training,
        Training {
            batches: 4,
            rows: 11,
            epochs: 11.0 / 8.0
        }
    );
    assert_eq!(run.report.statistics.nodes, 4);
    assert_eq!(run.final_pass, FinalPass { rows: 8 });
}

#[test]
fn a_budget_of_no_rows_trains_no_batch_and_labels_every_point() {
    let points = Points::new(vec![0.0, 1.0, 9.0, 10.0, 11.0], 5, 1).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();

    // 0.1 · 5 = 0.5 rows round to the even 0.
    let run = e_means::solve(&instance, options(0, 0.1, 2, 0.5), Limits::default()).unwrap();

    assert_eq!(run.schedule.batches, 0);
    assert_eq!(run.training, Training::default());
    assert_eq!(run.final_pass, FinalPass { rows: 5 });
    assert_eq!(instance.check(run.report.outcome.solution().unwrap()), Ok(()));
}

#[test]
fn revival_runs_only_above_two_dimensions() {
    // Ten identical points and two clusters: the seeds coincide, every point goes to
    // cluster 0, the lower index on the tie, and cluster 1 falls out of use.
    let trained_centroids = |dimension: usize| {
        let points = Points::new(vec![1.0; 10 * dimension], 10, dimension).unwrap();
        let instance = Instance::new(points.view(), 2).unwrap();
        let run = e_means::solve(&instance, options(0, 1.0, 1, 0.5), Limits::default()).unwrap();
        assert_eq!(run.training.batches, 10);
        run.report.outcome.solution().unwrap().assignment().centroids.clone()
    };

    // In two dimensions cluster 1 keeps its seed.
    assert_eq!(trained_centroids(2), [1.0; 4]);
    // In three, the fifth batch revives cluster 1 as a copy of cluster 0 moved by
    // (+δ, −δ, +δ). It takes no point in the closing pass, so it keeps that centroid, and
    // cluster 0 ends at the mean of its points.
    let centroids = trained_centroids(3);
    assert_eq!(centroids[..3], [1.0; 3]);
    assert!(
        centroids[3] > 1.0 && centroids[4] < 1.0 && centroids[5] > 1.0,
        "{centroids:?}"
    );
}

#[test]
fn no_result_beats_the_oracle() {
    // Three dimensions, where revival is on.
    for seed in 0..20 {
        let points = uniform_points::<f64>(8, 3, -1.0..1.0, seed).unwrap();
        for clusters in 1..=4 {
            let instance = Instance::new(points.view(), clusters).unwrap();
            let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
            let optimum = oracle.outcome.solution().unwrap().cost();
            let run = e_means::solve(&instance, options(seed, 3.0, 2, 0.5), Limits::default()).unwrap();
            assert_eq!(run.report.outcome.status(), Status::Feasible);
            let solution = run.report.outcome.solution().unwrap();
            assert_eq!(instance.check(solution), Ok(()));
            let cost = solution.cost();
            assert!(
                cost >= optimum,
                "seed {seed}, k = {clusters}: {cost} is below {optimum}"
            );
        }
    }
}

/// One mixture of the corpus, and e-means's SSE relative to Lloyd@25's for each seed.
struct Measured {
    mixture: GaussianMixture,
    relative_sse: [f64; 3],
}

/// The epoch budget, batch size and peak step of the corpus runs, explicit because the
/// scaling laws are not fitted to problems this small.
const EPOCHS: f64 = 3.0;
const BATCH_SIZE: usize = 256;
const PEAK_STEP: f64 = 0.5;

/// The corpus of `docs/algorithms/clustering-e-means.md`, with what was measured.
///
/// Each mixture runs with uniform seeding and seeds 0, 1 and 2, as e-means with
/// [`EPOCHS`], [`BATCH_SIZE`] and [`PEAK_STEP`], and as Lloyd with at most 25
/// iterations, k the mixture's clusters. The same seeding and seed give both the same
/// initial centroids. The ratios are records of what this code does, rounded to six
/// decimals, not bounds that e-means guarantees.
const CORPUS: [Measured; 2] = [
    Measured {
        mixture: GaussianMixture {
            points: 5000,
            dimension: 4,
            clusters: 8,
            centre_range: 100.0,
            deviation: 20.0,
            seed: 2,
        },
        relative_sse: [1.000564, 0.999464, 1.000009],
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
        relative_sse: [1.000003, 1.043619, 0.999440],
    },
];

#[test]
fn the_sse_relative_to_lloyd_at_25_on_the_corpus_is_as_recorded() {
    for Measured { mixture, relative_sse } in CORPUS {
        let points = gaussian_mixture::<f64>(&mixture).unwrap();
        let instance = Instance::new(points.view(), mixture.clusters).unwrap();
        for (seed, recorded) in (0..).zip(relative_sse) {
            let run = e_means::solve(
                &instance,
                options(seed, EPOCHS, BATCH_SIZE, PEAK_STEP),
                Limits::default(),
            )
            .unwrap();
            let clustering = run.report.outcome.solution().unwrap();
            assert_eq!(instance.check(clustering), Ok(()));
            let lloyd_options = lloyd::Options {
                seeding: Seeding::Uniform,
                seed,
                max_iterations: NonZeroU32::new(25),
            };
            let lloyd = lloyd::solve(&instance, lloyd_options, Limits::default()).unwrap();
            let ratio = clustering.cost() / lloyd.outcome.solution().unwrap().cost();
            assert!(
                (ratio - recorded).abs() < 1e-6,
                "{} points, seed {seed}: {ratio} is not the recorded {recorded}",
                mixture.points
            );
        }
    }
}
