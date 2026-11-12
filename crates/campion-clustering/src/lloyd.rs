//! Lloyd's algorithm for k-means (solver `clustering.lloyd`).
//!
//! From initial centres chosen by a [`Seeding`], it alternates two steps: move each point
//! to its nearest centroid, then move each centroid to the mean of its cluster. It stops
//! when no point moves, at its iteration cap, or at the time limit, and reports a local
//! optimum as [`Feasible`](campion_core::Outcome::Feasible):
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, lloyd};
//! use campion_core::{Limits, SolutionChecker};
//!
//! let points = Points::new(vec![0.0_f32, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
//! let instance = Instance::new(points.view(), 2)?;
//! let report = lloyd::solve(&instance, lloyd::Options::default(), Limits::default())?;
//!
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering.assignment().labels[0], clustering.assignment().labels[1]);
//! assert_eq!(clustering.cost(), 2.5);
//! assert_eq!(instance.check(clustering), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! - A point keeps its cluster while that centroid is among the nearest, and otherwise
//!   moves to the nearest centroid of lowest index. In the first step every point takes
//!   the nearest centroid of lowest index.
//! - After each assignment step, each empty cluster in index order takes the point
//!   farthest from its centroid, the lowest index first on ties, from a cluster with a
//!   member to spare. So no cluster ends empty, and none that had members is emptied.
//! - Centroids are the clusters' means, summed in `f64` and rounded to the coordinate
//!   type.

use std::num::NonZeroU32;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::kmeans::kernel::{self, ClusterSums};
use crate::kmeans::seeding::{Seeding, initial_centres};
use crate::kmeans::{Clustering, Instance, NumericRangeError, partition_sse};
use crate::points::Coordinate;

/// The configuration of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// How to choose the initial centres.
    pub seeding: Seeding,
    /// The seed of the seeding's random choices.
    pub seed: u64,
    /// The most iterations to run, or `None` to run until no point moves.
    pub max_iterations: Option<NonZeroU32>,
}

impl Default for Options {
    /// Greedy k-means++ seeding with seed 0, and at most 300 iterations, as in
    /// scikit-learn.
    fn default() -> Self {
        Self {
            seeding: Seeding::GreedyKMeansPlusPlus,
            seed: 0,
            max_iterations: NonZeroU32::new(300),
        }
    }
}

/// Runs Lloyd's algorithm on `instance` and reports its clustering as feasible, with
/// the clusters' means as its centroids.
///
/// Each iteration is an assignment step and a centroid update. The statistics count
/// completed iterations as nodes, which a seed repeats exactly. Only `limits.time`
/// applies: after each iteration, the solve stops if the time is up, so even an expired
/// limit gives a clustering after one iteration. Iterations are capped by
/// [`Options::max_iterations`] instead of `limits.nodes`.
///
/// The cost is the partition SSE of the labels, as the checker computes it, so the two
/// agree exactly. Returns [`NumericRangeError`] if the arithmetic leaves its finite
/// range, as [`kmeans`](crate::kmeans#numeric-range) describes.
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: Options,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    let start = Instant::now();
    let points = instance.points();
    let centres = initial_centres(instance, options.seeding, options.seed)?;
    let mut centroids: Vec<T> = centres
        .iter()
        .flat_map(|&centre| points.point(centre))
        .copied()
        .collect();
    let mut labels = vec![0; points.point_count()];
    let mut statistics = Statistics::default();
    loop {
        let pass = kernel::assign(points, &centroids, &mut labels)?;
        let was_repaired = kernel::repair_empty(&mut labels, &pass.distances, pass.sums.sizes());
        // The seeds are not the means of the first labels, so the first step never
        // converges.
        let is_first = statistics.nodes == 0;
        if !is_first && !pass.labels_changed && !was_repaired {
            break;
        }
        let sums = if was_repaired {
            ClusterSums::of_labels(points, &labels, instance.clusters())
        } else {
            pass.sums
        };
        centroids = sums.means()?;
        statistics.nodes += 1;
        statistics.elapsed = start.elapsed();
        let is_capped = options
            .max_iterations
            .is_some_and(|cap| statistics.nodes >= u64::from(cap.get()));
        let is_out_of_time = limits.time.is_some_and(|time| statistics.elapsed >= time);
        if is_capped || is_out_of_time {
            break;
        }
    }
    let cost = partition_sse(points, &labels, instance.clusters())?;
    let solution = Solution::new(Clustering { labels, centroids }, cost).ok_or(NumericRangeError)?;
    statistics.elapsed = start.elapsed();
    Ok(Report {
        outcome: Outcome::Feasible {
            solution,
            lower_bound: None,
        },
        statistics,
    })
}
