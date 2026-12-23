//! One k-means assignment pass, serial and parallel, in `f32` and `f64`, for k in
//! {2, 16, 128, 1024, 4096} centroids and d in {2, 16, 128} dimensions.
//!
//! Run it with `cargo bench -p campion-clustering`. Each case clusters
//! n = clamp(2^28 / (k × d), 4,096, 131,072) seeded points of a Gaussian mixture of 100
//! components. Seven cases thus make n × k × d = 2^28 coordinate comparisons in a pass,
//! the six with k × d below 2^11 make fewer, and the two with k × d above 2^16 make
//! more. The minimum of 4,096 points keeps at least four chunks for the parallel pass.
//!
//! A pass is one Lloyd iteration from uniformly drawn seeds, so it also counts the
//! seeding draws, the centroid update and the SSE, which take time linear in the points
//! against the pass's points times centroids. The serial pass runs on a rayon pool of
//! one thread, which takes the serial kernel; the parallel pass runs on rayon's global
//! pool.

use std::fmt::{self, Display, Formatter};
use std::num::NonZeroU32;

use campion_clustering::generators::{GaussianMixture, gaussian_mixture};
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmeans::{Clustering, Instance};
use campion_clustering::{Coordinate, Points, lloyd};
use campion_core::{Limits, Report};
use divan::Bencher;
use rayon::ThreadPoolBuilder;

/// The number of coordinates a case aims to compare in one pass.
const WORK: usize = 1 << 28;
const MIN_POINTS: usize = 4096;
const MAX_POINTS: usize = 131_072;

/// The number of centroids and dimensions of one benchmark case.
#[derive(Debug, Clone, Copy)]
struct Case {
    clusters: usize,
    dimension: usize,
}

impl Case {
    fn points<T: Coordinate>(self) -> Points<T> {
        let points = (WORK / (self.clusters * self.dimension)).clamp(MIN_POINTS, MAX_POINTS);
        gaussian_mixture(&GaussianMixture {
            points,
            dimension: self.dimension,
            clusters: 100,
            centre_range: 100.0,
            deviation: 10.0,
            seed: 1,
        })
        .unwrap()
    }
}

impl Display for Case {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "k={} d={}", self.clusters, self.dimension)
    }
}

const fn case(clusters: usize, dimension: usize) -> Case {
    Case { clusters, dimension }
}

const CASES: [Case; 15] = [
    case(2, 2),
    case(2, 16),
    case(2, 128),
    case(16, 2),
    case(16, 16),
    case(16, 128),
    case(128, 2),
    case(128, 16),
    case(128, 128),
    case(1024, 2),
    case(1024, 16),
    case(1024, 128),
    case(4096, 2),
    case(4096, 16),
    case(4096, 128),
];

fn main() {
    divan::main();
}

fn one_pass<T: Coordinate>(points: &Points<T>, clusters: usize) -> Report<f64, Clustering<T>> {
    let instance = Instance::new(points.view(), clusters).unwrap();
    let options = lloyd::Options {
        seeding: Seeding::Uniform,
        seed: 1,
        max_iterations: NonZeroU32::new(1),
    };
    lloyd::solve(&instance, options, Limits::default()).unwrap()
}

#[divan::bench(types = [f32, f64], args = CASES, sample_count = 5, sample_size = 1)]
fn serial<T: Coordinate>(bencher: Bencher, case: Case) {
    let points = case.points::<T>();
    let pool = ThreadPoolBuilder::new().num_threads(1).build().unwrap();
    bencher.bench_local(|| pool.install(|| one_pass(&points, case.clusters)));
}

#[divan::bench(types = [f32, f64], args = CASES, sample_count = 5, sample_size = 1)]
fn parallel<T: Coordinate>(bencher: Bencher, case: Case) {
    let points = case.points::<T>();
    bencher.bench_local(|| one_pass(&points, case.clusters));
}
