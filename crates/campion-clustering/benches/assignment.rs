//! One k-means assignment pass, serial and parallel, over 100,000 seeded points of a
//! Gaussian mixture in 16 dimensions, against 100 centroids.
//!
//! Run it with `cargo bench -p campion-clustering`. A pass is one Lloyd iteration from
//! uniformly drawn seeds, so it also counts the seeding draws, the centroid update and
//! the SSE, which take time linear in the points against the pass's points times
//! centroids. The serial pass runs on a rayon pool of one thread, which takes the serial
//! kernel; the parallel pass runs on rayon's global pool.

use std::num::NonZeroU32;
use std::sync::LazyLock;

use campion_clustering::generators::{GaussianMixture, gaussian_mixture};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{Clustering, Instance};
use campion_clustering::{Points, lloyd};
use campion_core::{Limits, Report};
use divan::Bencher;
use rayon::ThreadPoolBuilder;

const CLUSTERS: usize = 100;

static POINTS: LazyLock<Points<f32>> = LazyLock::new(|| {
    gaussian_mixture(&GaussianMixture {
        points: 100_000,
        dimension: 16,
        clusters: CLUSTERS,
        centre_range: 100.0,
        deviation: 10.0,
        seed: 1,
    })
    .unwrap()
});

fn main() {
    LazyLock::force(&POINTS);
    divan::main();
}

fn one_pass() -> Report<f64, Clustering<f32>> {
    let instance = Instance::new(POINTS.view(), CLUSTERS).unwrap();
    let options = lloyd::Options {
        seeding: Seeding::Uniform,
        seed: 1,
        max_iterations: NonZeroU32::new(1),
    };
    lloyd::solve(&instance, options, Limits::default()).unwrap()
}

#[divan::bench(sample_count = 20, sample_size = 1)]
fn serial(bencher: Bencher) {
    let pool = ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    bencher.bench_local(|| pool.install(one_pass));
}

#[divan::bench(sample_count = 20, sample_size = 1)]
fn parallel(bencher: Bencher) {
    bencher.bench_local(one_pass);
}
