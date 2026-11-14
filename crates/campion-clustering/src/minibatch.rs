//! Sculley's mini-batch k-means (solver `clustering.minibatch`).
//!
//! From initial centres chosen by a [`Seeding`], each training batch draws a fixed number
//! of points and moves their nearest centroids towards them, with a step of one over the
//! number of points that centroid has taken so far. After its last batch, one full
//! assignment pass labels every point with its nearest trained centroid:
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, minibatch};
//! use campion_core::{Limits, SolutionChecker};
//!
//! let points = Points::new(vec![0.0_f32, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
//! let instance = Instance::new(points.view(), 2)?;
//! let run = minibatch::solve(&instance, minibatch::Options::default(), Limits::default())?;
//!
//! let clustering = run.report.outcome.solution().unwrap();
//! assert_eq!(clustering.assignment().labels[0], clustering.assignment().labels[1]);
//! assert_eq!(instance.check(clustering), Ok(()));
//! assert_eq!(run.training.batches, 100);
//! assert_eq!(run.final_pass.rows, 5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! These follow Algorithm 1 of Sculley, "Web-scale k-means clustering", WWW 2010.
//!
//! - A batch draws [`Options::batch_size`] points uniformly at random, with replacement,
//!   from the crate's generator seeded by the seed with its bits flipped by a fixed
//!   mask, so that the batches do not repeat the seeding's draws.
//! - Every point of a batch is first matched to its nearest centroid of lowest index,
//!   all against the centroids as the batch found them. Then, in batch order, each point
//!   adds one to its centroid's count c and moves that centroid to (1 − 1/c) times
//!   itself plus 1/c times the point, computed in `f64` and rounded to the coordinate
//!   type. Counts carry over from batch to batch. The first point a centroid takes
//!   replaces its seed, so from then on the centroid is the mean of the points it has
//!   taken, up to rounding.
//! - The final pass gives each point the nearest trained centroid of lowest index. A
//!   centroid may be nearest to no point, so a cluster may be empty.
//! - The trained centroids are not the means of the final clusters. The result holds
//!   the trained centroids, and its cost is the partition SSE of the labels, which the
//!   checker computes from the clusters' means.

use std::iter::zip;
use std::num::{NonZeroU32, NonZeroUsize};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::kmeans::kernel::{self, nearest_centroid};
use crate::kmeans::seeding::{Seeding, initial_centres};
use crate::kmeans::{Clustering, Instance, NumericRangeError, partition_sse};
use crate::points::{Coordinate, PointsView};
use crate::random::SplitMix64;

/// Flips the bits of the seed for the batch draws, so that they and the seeding draw
/// from different streams.
const BATCH_STREAM: u64 = 0x6d69_6e69_6261_7463;

/// The configuration of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// How to choose the initial centres.
    pub seeding: Seeding,
    /// The seed of the seeding and of the batch draws.
    pub seed: u64,
    /// The number of points each batch draws.
    pub batch_size: NonZeroUsize,
    /// The most training batches to run.
    pub max_iterations: NonZeroU32,
}

impl Default for Options {
    /// Greedy k-means++ seeding with seed 0, and at most 100 batches of 1024 points,
    /// scikit-learn's batch size.
    fn default() -> Self {
        Self {
            seeding: Seeding::GreedyKMeansPlusPlus,
            seed: 0,
            batch_size: NonZeroUsize::new(1024).expect("1024 is not zero"),
            max_iterations: NonZeroU32::new(100).expect("100 is not zero"),
        }
    }
}

/// What [`solve`] found and how much work it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<T> {
    /// The clustering: the labels of the final pass and the trained centroids. Its
    /// statistics count completed training batches as nodes, and the elapsed time covers
    /// the whole solve, the final pass included.
    pub report: Report<f64, Clustering<T>>,
    /// The work of the training batches.
    pub training: Training,
    /// The work of the final assignment pass.
    pub final_pass: FinalPass,
}

/// The work of the training batches, which a seed repeats exactly when no time limit
/// stops them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Training {
    /// The training batches completed.
    pub batches: u64,
    /// The points drawn by those batches, repeats included.
    pub rows: u64,
}

/// The work of the final assignment pass, which runs whatever the limits and the cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct FinalPass {
    /// The points assigned, which is every point.
    pub rows: usize,
}

/// Runs mini-batch k-means on `instance` and reports its clustering as feasible, with
/// the trained centroids as its centroids.
///
/// Training runs [`Options::max_iterations`] batches, unless `limits.time` is up
/// before one starts, so an expired limit gives no batch at all and labels from the
/// seeds. The final assignment pass runs after training whatever the limits, and does
/// not count towards them. `limits.nodes` does not apply.
///
/// The cost is the partition SSE of the labels, as the checker computes it, so the two
/// agree exactly. Returns [`NumericRangeError`] if the arithmetic leaves its finite
/// range, as [`kmeans`](crate::kmeans#numeric-range) describes.
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: Options,
    limits: Limits,
) -> Result<Run<T>, NumericRangeError> {
    let start = Instant::now();
    let points = instance.points();
    let centres = initial_centres(instance, options.seeding, options.seed)?;
    let mut centroids: Vec<T> = centres
        .iter()
        .flat_map(|&centre| points.point(centre))
        .copied()
        .collect();
    let mut counts = vec![0; instance.clusters()];
    let mut random = SplitMix64 {
        state: options.seed ^ BATCH_STREAM,
    };
    let mut batch = vec![0; options.batch_size.get()];
    let mut training = Training::default();
    while training.batches < u64::from(options.max_iterations.get()) {
        let is_out_of_time = limits.time.is_some_and(|time| start.elapsed() >= time);
        if is_out_of_time {
            break;
        }
        batch.fill_with(|| random.below(points.point_count()));
        train(points, &batch, &mut centroids, &mut counts)?;
        training.batches += 1;
        training.rows += batch.len() as u64;
    }

    let mut labels = vec![0; points.point_count()];
    kernel::assign(points, &centroids, &mut labels)?;
    let final_pass = FinalPass { rows: labels.len() };
    let cost = partition_sse(points, &labels, instance.clusters())?;
    let solution = Solution::new(Clustering { labels, centroids }, cost).ok_or(NumericRangeError)?;
    let statistics = Statistics {
        nodes: training.batches,
        elapsed: start.elapsed(),
    };
    Ok(Run {
        report: Report {
            outcome: Outcome::Feasible {
                solution,
                lower_bound: None,
            },
            statistics,
        },
        training,
        final_pass,
    })
}

/// Trains `centroids`, k × d coordinates row-major, on the points of `batch`, by the
/// rules of the [module](self). `counts` holds how many points each centroid has taken,
/// and grows by the batch.
fn train<T: Coordinate>(
    points: PointsView<'_, T>,
    batch: &[usize],
    centroids: &mut [T],
    counts: &mut [u64],
) -> Result<(), NumericRangeError> {
    let nearest = batch
        .iter()
        .map(|&row| {
            let nearest = nearest_centroid(points.point(row), centroids, 0);
            if nearest.distance.is_finite() {
                Ok(nearest.label)
            } else {
                Err(NumericRangeError)
            }
        })
        .collect::<Result<Vec<usize>, NumericRangeError>>()?;
    let dimension = points.dimension();
    for (&row, &label) in zip(batch, &nearest) {
        counts[label] += 1;
        let step = 1.0 / counts[label] as f64;
        let centroid = &mut centroids[label * dimension..(label + 1) * dimension];
        for (coordinate, &target) in zip(centroid, points.point(row)) {
            let moved = T::from_f64((1.0 - step) * coordinate.to_f64() + step * target.to_f64());
            if !moved.is_finite() {
                return Err(NumericRangeError);
            }
            *coordinate = moved;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Points;

    #[test]
    fn each_point_moves_its_centroid_by_one_over_its_count() {
        let points = Points::new(vec![0.0, 2.0, 4.0, 10.0, 14.0], 5, 1).unwrap();
        let mut centroids = vec![1.0, 12.0];
        let mut counts = vec![0, 0];

        // Against the centroids 1 and 12, points 0, 2 and 4 are nearest the first and
        // 10 the second. With steps 1, 1/2 and 1/3 the first centroid goes 1 → 0 → 1 → 2,
        // the mean of the three, and the second goes 12 → 10 with step 1.
        train(points.view(), &[0, 1, 2, 3], &mut centroids, &mut counts).unwrap();
        assert_eq!(centroids, [2.0, 10.0]);
        assert_eq!(counts, [3, 1]);

        // The counts carry over: 14 moves the second centroid halfway, 10 → 12, and 4
        // moves the first a quarter of the way, 2 → 2.5.
        train(points.view(), &[4, 2], &mut centroids, &mut counts).unwrap();
        assert_eq!(centroids, [2.5, 12.0]);
        assert_eq!(counts, [4, 2]);
    }

    #[test]
    fn a_batch_matches_its_points_before_moving_any_centroid() {
        let points = Points::new(vec![0.0, 3.0], 2, 1).unwrap();
        let mut counts = vec![0, 0];

        // Point 3 is nearer 1 than 5.5. Once point 0 has pulled the first centroid to 0,
        // it would be nearer 5.5, but it was matched before that move, so both points
        // go to the first centroid: 1 → 0 → 1.5.
        let mut centroids = vec![1.0, 5.5];
        train(points.view(), &[0, 1], &mut centroids, &mut counts).unwrap();
        assert_eq!(centroids, [1.5, 5.5]);
        assert_eq!(counts, [2, 0]);
    }
}
