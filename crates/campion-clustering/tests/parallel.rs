//! With the `parallel` feature, Lloyd, Hamerly, mini-batch k-means and e-means give the
//! same bits on rayon pools of several threads as the serial kernel, which a pool of one
//! thread runs.

#![cfg(feature = "parallel")]

use std::num::{NonZeroU32, NonZeroUsize};

use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
use campion_clustering::generators::{GaussianMixture, gaussian_mixture};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{Clustering, Instance};
use campion_clustering::{Coordinate, Points, hamerly, lloyd, minibatch};
use campion_core::{Limits, Report};
use rayon::ThreadPoolBuilder;

/// Five chunks of the kernel, the last one partial.
const POINTS: usize = 4500;
const CLUSTERS: usize = 12;
const THREADS: [usize; 3] = [2, 3, 8];

/// A clustering's labels, the bits of its centroids and cost, and its iterations.
#[derive(Debug, PartialEq, Eq)]
struct Bits {
    labels: Vec<usize>,
    centroids: Vec<u64>,
    cost: u64,
    nodes: u64,
}

impl Bits {
    fn of<T: Coordinate>(report: &Report<f64, Clustering<T>>) -> Self {
        let solution = report.outcome.solution().unwrap();
        let clustering = solution.assignment();
        Self {
            labels: clustering.labels.clone(),
            centroids: clustering
                .centroids
                .iter()
                .map(|centroid| centroid.to_f64().to_bits())
                .collect(),
            cost: solution.cost().to_bits(),
            nodes: report.statistics.nodes,
        }
    }
}

fn mixture<T: Coordinate>(seed: u64) -> Points<T> {
    gaussian_mixture(&GaussianMixture {
        points: POINTS,
        dimension: 3,
        clusters: CLUSTERS,
        centre_range: 100.0,
        deviation: 15.0,
        seed,
    })
    .unwrap()
}

/// Asserts that `solve` gives the same bits on pools of several threads as on a pool of
/// one, and that it iterated more than once.
fn assert_matches_serial(solve: impl Fn() -> Bits + Sync) {
    let in_pool = |threads| {
        let pool = ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        pool.install(&solve)
    };
    let serial = in_pool(1);
    assert!(serial.nodes > 1, "too few iterations to compare");
    for threads in THREADS {
        assert_eq!(in_pool(threads), serial, "{threads} threads differ from one");
    }
}

fn lloyd_and_hamerly_match_serial<T: Coordinate>() {
    for seed in 0..3 {
        let points = mixture::<T>(seed);
        let instance = Instance::new(points.view(), CLUSTERS).unwrap();
        let options = lloyd::Options {
            seed,
            ..lloyd::Options::default()
        };
        assert_matches_serial(|| Bits::of(&lloyd::solve(&instance, options, Limits::default()).unwrap()));
        assert_matches_serial(|| Bits::of(&hamerly::solve(&instance, options, Limits::default()).unwrap()));
    }
}

#[test]
fn lloyd_and_hamerly_match_serial_in_f32() {
    lloyd_and_hamerly_match_serial::<f32>();
}

#[test]
fn lloyd_and_hamerly_match_serial_in_f64() {
    lloyd_and_hamerly_match_serial::<f64>();
}

fn minibatch_matches_serial<T: Coordinate>() {
    for seed in 0..3 {
        let points = mixture::<T>(seed);
        let instance = Instance::new(points.view(), CLUSTERS).unwrap();
        // Batches of three chunks, so that training shares out its matching too.
        let options = minibatch::Options {
            seeding: Seeding::KMeansPlusPlus,
            seed,
            batch_size: NonZeroUsize::new(2500).unwrap(),
            max_iterations: NonZeroU32::new(20).unwrap(),
        };
        assert_matches_serial(|| {
            let run = minibatch::solve(&instance, options, Limits::default()).unwrap();
            Bits::of(&run.report)
        });
    }
}

#[test]
fn minibatch_matches_serial_in_f32() {
    minibatch_matches_serial::<f32>();
}

#[test]
fn minibatch_matches_serial_in_f64() {
    minibatch_matches_serial::<f64>();
}

fn e_means_matches_serial<T: Coordinate>() {
    for seed in 0..3 {
        let points = mixture::<T>(seed);
        // Four times as many clusters as components, in three dimensions, so that some
        // fall out of use: revival, after the fifth and tenth batches, splits clusters
        // for one of these seeds in each coordinate type.
        // Batches of 1100 points take two chunks, so their matching and sums are shared
        // out. A fractional budget gives passes of 4500, 2250 and 4500 points, the last
        // of which finalises.
        let instance = Instance::new(points.view(), 4 * CLUSTERS).unwrap();
        let options = e_means::Options {
            seeding: Seeding::Uniform,
            seed,
            epochs: Epochs::new(2.5).unwrap(),
            batch_size: Some(BatchSize::new(1100).unwrap()),
            peak_step: Some(PeakStep::new(0.5).unwrap()),
        };
        assert_matches_serial(|| {
            let run = e_means::solve(&instance, options, Limits::default()).unwrap();
            Bits::of(&run.report)
        });
    }
}

#[test]
fn e_means_matches_serial_in_f32() {
    e_means_matches_serial::<f32>();
}

#[test]
fn e_means_matches_serial_in_f64() {
    e_means_matches_serial::<f64>();
}
