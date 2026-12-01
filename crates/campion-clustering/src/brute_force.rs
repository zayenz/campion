//! The exhaustive solvers of the crate, which are its oracle (solver
//! `clustering.brute_force`).
//!
//! [`solve`] tries every partition of the points into exactly k non-empty clusters, for
//! k-means, so the algorithms and the checker can be compared with it on small
//! instances:
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, brute_force};
//! use campion_core::{Limits, Outcome};
//!
//! let points = Points::new(vec![0.0, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
//! let report = brute_force::solve(&Instance::new(points.view(), 2)?, Limits::default())?;
//!
//! let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clustering.assignment().labels, [0, 0, 1, 1, 1]);
//! assert_eq!(clustering.assignment().centroids, [0.5, 10.0]);
//! assert_eq!(clustering.cost(), 2.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`solve_kmedoids`] tries every set of k medoids, for k-medoids:
//!
//! ```
//! use campion_clustering::kmedoids::Instance;
//! use campion_clustering::{Dissimilarity, brute_force};
//! use campion_core::{Limits, Outcome};
//!
//! // Objects at 0, 1, 10 and 12 on a line.
//! #[rustfmt::skip]
//! let entries = [
//!     0_i64, 1, 10, 12,
//!     1, 0, 9, 11,
//!     10, 9, 0, 2,
//!     12, 11, 2, 0,
//! ];
//! let matrix = Dissimilarity::from_square(&entries, 4)?;
//! let report = brute_force::solve_kmedoids(&Instance::new(&matrix, 2)?, Limits::default())?;
//!
//! let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clustering.assignment().medoids, [0, 2]);
//! assert_eq!(clustering.cost(), 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`solve_kcenter`] tries every set of k centres, for k-center:
//!
//! ```
//! use campion_clustering::kcenter::Instance;
//! use campion_clustering::{Dissimilarity, brute_force};
//! use campion_core::{Limits, Outcome};
//!
//! // Objects at 0, 1, 10 and 12 on a line.
//! #[rustfmt::skip]
//! let entries = [
//!     0_i64, 1, 10, 12,
//!     1, 0, 9, 11,
//!     10, 9, 0, 2,
//!     12, 11, 2, 0,
//! ];
//! let matrix = Dissimilarity::from_square(&entries, 4)?;
//! let report = brute_force::solve_kcenter(&Instance::new(&matrix, 2)?, Limits::default())?;
//!
//! let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clustering.assignment().centres, [0, 2]);
//! assert_eq!(clustering.cost(), 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::kmeans::kernel::ClusterSums;
use crate::kmeans::{Clustering, Instance, NumericRangeError, partition_sse};
use crate::points::Coordinate;

mod kcenter;
mod kmedoids;

pub use kcenter::solve_kcenter;
pub use kmedoids::{MAX_OBJECTS, TooManyObjects, solve_kmedoids};

/// The most points that [`solve`] accepts. Twelve points have at most 1,379,400
/// partitions into a fixed number of clusters.
pub const MAX_POINTS: usize = 12;

/// Solves the instance by examining every partition into exactly k non-empty clusters,
/// and keeping the first of least partition SSE.
///
/// Partitions are labellings in which each point's label is at most one more than the
/// largest before it, so the first point has label 0 and each partition appears once.
/// They come in lexicographic order of their labels. A partition whose SSE is not
/// finite is skipped. The centroids are the clusters' means.
///
/// Each partition examined is a search node in the statistics. Before each, it stops
/// if `limits` are reached, and then reports the best clustering so far as feasible,
/// or an unknown outcome if it has none.
///
/// An instance of more than [`MAX_POINTS`] points is [`BruteForceError::TooManyPoints`],
/// and one where no partition has a finite SSE, or the best has means that are not
/// finite, is [`BruteForceError::NumericRange`].
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, BruteForceError> {
    let start = Instant::now();
    let points = instance.points().point_count();
    if points > MAX_POINTS {
        return Err(BruteForceError::TooManyPoints { points });
    }
    let mut search = Search {
        instance,
        limits,
        start,
        statistics: Statistics::default(),
        labels: Vec::with_capacity(points),
        best: None,
        is_stopped: false,
    };
    search.extend(0);
    let Search {
        best,
        is_stopped,
        mut statistics,
        ..
    } = search;
    statistics.elapsed = start.elapsed();
    let outcome = match (best, is_stopped) {
        (Some(best), false) => Outcome::Optimal {
            solution: solution(instance, best)?,
            witness: (),
        },
        (Some(best), true) => Outcome::Feasible {
            solution: solution(instance, best)?,
            bound: None,
        },
        (None, true) => Outcome::Unknown { bound: None },
        (None, false) => return Err(BruteForceError::NumericRange(NumericRangeError)),
    };
    Ok(Report { outcome, statistics })
}

/// A labelling with its partition SSE.
struct Scored {
    labels: Vec<usize>,
    sse: f64,
}

/// The state of the enumeration, which extends a prefix of labels point by point.
struct Search<'i, 'a, T> {
    instance: &'i Instance<'a, T>,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    labels: Vec<usize>,
    best: Option<Scored>,
    is_stopped: bool,
}

impl<T: Coordinate> Search<'_, '_, T> {
    /// Examines every partition that extends the current labels, which use the first
    /// `opened` clusters.
    fn extend(&mut self, opened: usize) {
        let points = self.instance.points().point_count();
        let remaining = points - self.labels.len();
        if remaining == 0 {
            self.examine();
            return;
        }
        let wanted = self.instance.clusters();
        // Joining an open cluster leaves one point fewer to open the missing ones.
        if remaining > wanted - opened {
            for label in 0..opened {
                self.descend(label, opened);
            }
        }
        if opened < wanted {
            self.descend(opened, opened + 1);
        }
    }

    /// Labels the next point with `label` and extends that, with `opened` clusters open.
    fn descend(&mut self, label: usize, opened: usize) {
        if self.is_stopped {
            return;
        }
        self.labels.push(label);
        self.extend(opened);
        self.labels.pop();
    }

    /// Scores the complete labelling, unless a limit stops the search first.
    fn examine(&mut self) {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            self.is_stopped = true;
            return;
        }
        self.statistics.nodes += 1;
        let Ok(sse) = partition_sse(self.instance.points(), &self.labels, self.instance.clusters()) else {
            return;
        };
        if self.best.as_ref().is_none_or(|best| sse < best.sse) {
            self.best = Some(Scored {
                labels: self.labels.clone(),
                sse,
            });
        }
    }
}

fn solution<T: Coordinate>(
    instance: &Instance<'_, T>,
    best: Scored,
) -> Result<Solution<f64, Clustering<T>>, BruteForceError> {
    let centroids = ClusterSums::of_labels(instance.points(), &best.labels, instance.clusters()).means()?;
    let clustering = Clustering {
        labels: best.labels,
        centroids,
    };
    Ok(Solution::new(clustering, best.sse).expect("only a finite SSE is kept"))
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The instance has `points` points, more than [`MAX_POINTS`].
    TooManyPoints { points: usize },
    /// No partition has a finite SSE, or the best has means that are not finite.
    NumericRange(NumericRangeError),
}

impl From<NumericRangeError> for BruteForceError {
    fn from(error: NumericRangeError) -> Self {
        Self::NumericRange(error)
    }
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyPoints { points } => write!(
                formatter,
                "{points} points are more than the {MAX_POINTS} that brute force takes"
            ),
            Self::NumericRange(error) => error.fmt(formatter),
        }
    }
}

impl Error for BruteForceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::TooManyPoints { .. } => None,
            Self::NumericRange(error) => Some(error),
        }
    }
}

/// Moves `subset`, increasing indices below `objects`, to the next such subset of its
/// size in lexicographic order, and returns whether there was one.
fn advance(subset: &mut [usize], objects: usize) -> bool {
    let size = subset.len();
    // Position i holds at most objects − size + i, so that the positions after it fit.
    let Some(last_movable) = (0..size)
        .rev()
        .find(|&position| subset[position] < objects - size + position)
    else {
        return false;
    };
    subset[last_movable] += 1;
    for position in last_movable + 1..size {
        subset[position] = subset[position - 1] + 1;
    }
    true
}
