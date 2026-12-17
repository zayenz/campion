//! Lloyd's algorithm for k-means (solver `clustering.lloyd`).
//!
//! From initial centres chosen by a [`Seeding`], or by the caller through [`solve_from`],
//! it alternates two steps: move each point to its nearest centroid, then move each
//! centroid to the mean of its cluster. It stops when no point moves, at its iteration
//! cap, or at the time limit, and reports a local optimum as
//! [`Feasible`](campion_core::Outcome::Feasible):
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

use std::mem;
use std::num::NonZeroU32;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::kmeans::kernel::{self, ClusterSums, Pass};
use crate::kmeans::seeding::{Centres, Seeding, initial_centres};
use crate::kmeans::{Clustering, Instance, NumericRangeError, partition_sse};
use crate::points::{Coordinate, PointsView};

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
/// completed iterations as nodes. The tighter of `limits.nodes` and
/// [`Options::max_iterations`] applies. A zero node budget returns [`Outcome::Unknown`].
/// The time limit is checked after each iteration, so even an expired time limit
/// allows the first iteration when the node budget permits it.
///
/// The cost is the partition SSE of the labels, as the checker computes it, so the two
/// agree exactly. Returns [`NumericRangeError`] if the arithmetic leaves its finite
/// range, as [`kmeans`](crate::kmeans#numeric-range) describes.
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: Options,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    let budget = Budget::starting_now(options.max_iterations, limits);
    let centres = initial_centres(instance, options.seeding, options.seed)?;
    iterate(instance, &centres, budget, &mut FullScan::default())
}

/// Runs Lloyd's algorithm on `instance` from the caller's initial `centres`, with at most
/// `max_iterations` iterations, or until no point moves for `None`, and reports as
/// [`solve`] does.
///
/// # Panics
///
/// If `centres` were chosen for an instance with another number of points or clusters.
pub fn solve_from<T: Coordinate>(
    instance: &Instance<'_, T>,
    centres: &Centres,
    max_iterations: Option<NonZeroU32>,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    assert!(centres.fits(instance), "the centres were chosen for another instance");
    let budget = Budget::starting_now(max_iterations, limits);
    iterate(instance, centres.indices(), budget, &mut FullScan::default())
}

/// What stops [`iterate`]: its iteration cap and its limits, timed from `started`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    max_iterations: Option<NonZeroU32>,
    limits: Limits,
    started: Instant,
}

impl Budget {
    /// Returns a budget of `max_iterations` and `limits` whose time starts now.
    pub(crate) fn starting_now(max_iterations: Option<NonZeroU32>, limits: Limits) -> Self {
        Self {
            max_iterations,
            limits,
            started: Instant::now(),
        }
    }
}

/// The assignment step of an iteration, which [`iterate`] runs.
///
/// Every step must move the points exactly as [`kernel::assign`] does, so that each
/// gives Lloyd's iterates.
pub(crate) trait AssignmentStep<T> {
    /// Moves each point in `labels` to its nearest centroid by the rule of
    /// [`kernel::assign`], and returns what it found.
    fn assign(
        &mut self,
        points: PointsView<'_, T>,
        centroids: &[T],
        labels: &mut [usize],
    ) -> Result<Pass<T>, NumericRangeError>;

    /// Learns that the centroids moved from `previous` to `current`, with each point
    /// labelled as in `labels`. `was_repaired` tells whether the empty-cluster repair
    /// moved points after the last [`assign`](Self::assign).
    fn centroids_moved(&mut self, labels: &[usize], previous: &[T], current: &[T], was_repaired: bool);

    /// Returns how many point-centroid distances the step has computed.
    #[cfg_attr(not(test), expect(dead_code, reason = "only tests compare the counts"))]
    fn distance_count(&self) -> u64;
}

/// Lloyd's own assignment step, which compares each point with every centroid.
#[derive(Debug, Default)]
pub(crate) struct FullScan {
    distance_count: u64,
}

impl<T: Coordinate> AssignmentStep<T> for FullScan {
    fn assign(
        &mut self,
        points: PointsView<'_, T>,
        centroids: &[T],
        labels: &mut [usize],
    ) -> Result<Pass<T>, NumericRangeError> {
        self.distance_count += (labels.len() * (centroids.len() / points.dimension())) as u64;
        kernel::assign(points, centroids, labels)
    }

    fn centroids_moved(&mut self, _labels: &[usize], _previous: &[T], _current: &[T], _was_repaired: bool) {}

    fn distance_count(&self) -> u64 {
        self.distance_count
    }
}

/// Runs Lloyd's iterations on `instance` from the points `centres`, with `step` as the
/// assignment step, under the rules of [`solve`] and within `budget`.
pub(crate) fn iterate<T: Coordinate>(
    instance: &Instance<'_, T>,
    centres: &[usize],
    budget: Budget,
    step: &mut impl AssignmentStep<T>,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    if budget.limits.nodes == Some(0) {
        return Ok(Report {
            outcome: Outcome::Unknown { bound: None },
            statistics: Statistics {
                nodes: 0,
                elapsed: budget.started.elapsed(),
            },
        });
    }
    let points = instance.points();
    let mut centroids: Vec<T> = centres
        .iter()
        .flat_map(|&centre| points.point(centre))
        .copied()
        .collect();
    let mut labels = vec![0; points.point_count()];
    let mut statistics = Statistics::default();
    loop {
        let pass = step.assign(points, &centroids, &mut labels)?;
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
        let previous = mem::replace(&mut centroids, sums.means()?);
        step.centroids_moved(&labels, &previous, &centroids, was_repaired);
        statistics.nodes += 1;
        statistics.elapsed = budget.started.elapsed();
        let is_capped = budget
            .max_iterations
            .is_some_and(|cap| statistics.nodes >= u64::from(cap.get()));
        if is_capped || budget.limits.is_reached_by(&statistics) {
            break;
        }
    }
    let cost = partition_sse(points, &labels, instance.clusters())?;
    let solution = Solution::new(Clustering { labels, centroids }, cost).ok_or(NumericRangeError)?;
    statistics.elapsed = budget.started.elapsed();
    Ok(Report {
        outcome: Outcome::Feasible { solution, bound: None },
        statistics,
    })
}
