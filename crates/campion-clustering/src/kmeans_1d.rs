//! Exact k-means of one-dimensional points by dynamic programming (solver
//! `clustering.kmeans_1d`).
//!
//! On a line, every optimal cluster is a segment: consecutive points in sorted order, so
//! the optimum is a split of the sorted points into k segments. [`solve`] finds it with
//! the divide-and-conquer dynamic programme of Grønlund et al. and reports it as
//! [`Optimal`](campion_core::Outcome::Optimal):
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, kmeans_1d};
//! use campion_core::{Limits, Outcome};
//!
//! let points = Points::new(vec![9.0, 0.0, 10.0, 1.0, 11.0], 5, 1)?;
//! let report = kmeans_1d::solve(&Instance::new(points.view(), 2)?, Limits::default())?;
//!
//! let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
//! assert_eq!(clustering.assignment().labels, [1, 0, 1, 0, 1]);
//! assert_eq!(clustering.assignment().centroids, [0.5, 10.0]);
//! assert_eq!(clustering.cost(), 2.5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # What `Optimal` means in floating point
//!
//! The programme compares segment costs, the SSE of each segment of consecutive sorted
//! points. The raw formula Σx² − (Σx)²/m cancels badly for large values close together:
//! on `[1e12, 1e12 + 1, 1e12 + 2]` it is far from the true SSE of 2 in `f64`. So the
//! points are first centred on the middle sorted point, and the prefix sums of the
//! centred values and their squares are kept in double-double arithmetic, with about 106
//! bits. A segment's cost then differs from its exact SSE by roughly 2⁻¹⁰⁴ · n · R²,
//! where R is the largest distance from the middle point, besides the rounding of each
//! point's centred value to `f64`.
//!
//! `Optimal` therefore means that no split of the sorted points into k segments has a
//! lower total of these segment costs, so the true optimum lies within that error of the
//! clustering found. The reported cost is the partition SSE of the labels, which the
//! checker recomputes in `f64` with its own rounding.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::{Range, RangeInclusive};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::kmeans::kernel::ClusterSums;
use crate::kmeans::{Clustering, Instance, NumericRangeError, partition_sse};
use crate::points::Coordinate;

use double_double::DoubleDouble;

mod double_double;

/// Solves a one-dimensional instance exactly and reports the clustering as optimal.
///
/// Clusters are numbered from the smallest values up, and the centroids are the
/// clusters' means. Points of equal value may fall in different clusters when there
/// are more clusters than distinct values.
///
/// It takes O(k · n log n) time and O(k · n) memory after sorting. One node is one row
/// of the programme after the first, the row for one more cluster, so a finished solve
/// counts k − 1 nodes. Before each such row, the solve stops once `limits` are reached
/// and reports an unknown outcome; a zero node budget or an expired time limit stops
/// it before any row, so only k = 1 is still solved.
///
/// Points in more than one dimension are [`KMeans1dError::NotOneDimensional`], and
/// points too far apart for the arithmetic are [`KMeans1dError::NumericRange`].
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, KMeans1dError> {
    let start = Instant::now();
    let points = instance.points();
    if points.dimension() != 1 {
        return Err(KMeans1dError::NotOneDimensional {
            dimension: points.dimension(),
        });
    }
    let values: Vec<f64> = points.coordinates().iter().map(|value| value.to_f64()).collect();
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&first, &second| values[first].total_cmp(&values[second]));
    let sorted: Vec<f64> = order.iter().map(|&point| values[point]).collect();
    let costs = SegmentCosts::new(&sorted)?;
    let must_stop = |rows: u64| {
        let spent = Statistics {
            nodes: rows,
            elapsed: start.elapsed(),
        };
        limits.is_reached_by(&spent)
    };
    let segment_starts = match optimal_segment_starts(&costs, instance.clusters(), must_stop) {
        Ok(segment_starts) => segment_starts,
        Err(Stopped { rows }) => {
            let statistics = Statistics {
                nodes: rows,
                elapsed: start.elapsed(),
            };
            let outcome = Outcome::Unknown { bound: None };
            return Ok(Report { outcome, statistics });
        }
    };

    let mut labels = vec![0; values.len()];
    for (cluster, segment) in segments(&segment_starts, sorted.len()).enumerate() {
        for &point in &order[segment] {
            labels[point] = cluster;
        }
    }
    let centroids = ClusterSums::of_labels(points, &labels, instance.clusters()).means()?;
    let cost = partition_sse(points, &labels, instance.clusters())?;
    let solution = Solution::new(Clustering { labels, centroids }, cost).ok_or(NumericRangeError)?;
    let statistics = Statistics {
        nodes: segment_starts.len() as u64 - 1,
        elapsed: start.elapsed(),
    };
    Ok(Report {
        outcome: Outcome::Optimal { solution, witness: () },
        statistics,
    })
}

/// Returns the ranges of sorted points from each start in `starts` to the next, the
/// last ending at `count`.
fn segments(starts: &[usize], count: usize) -> impl Iterator<Item = Range<usize>> + '_ {
    let ends = starts.iter().skip(1).copied().chain([count]);
    starts.iter().zip(ends).map(|(&start, end)| start..end)
}

/// Splits the sorted points into `clusters` segments of least total segment cost, and
/// returns the index of each segment's first point. Before each row after the first,
/// `must_stop` gets the rows filled after the first, and if it says so, the programme
/// stops with that count.
///
/// Row i of the programme holds, for each prefix of m points, the least cost of
/// splitting it into i segments: the least over the start j of the last segment of
/// row i − 1's cost at j plus the cost of points j..m. As m grows, the best j does not
/// fall, which [`Row::fill`] uses to search each row by divide and conquer.
fn optimal_segment_starts(
    costs: &SegmentCosts,
    clusters: usize,
    must_stop: impl Fn(u64) -> bool,
) -> Result<Vec<usize>, Stopped> {
    let count = costs.point_count();
    let first = Row {
        best: (0..=count)
            .map(|end| if end == 0 { f64::INFINITY } else { costs.sse(0, end) })
            .collect(),
        last_starts: vec![0; count + 1],
    };
    let mut rows = vec![first];
    for segment_count in 2..=clusters {
        let filled = rows.len() as u64 - 1;
        if must_stop(filled) {
            return Err(Stopped { rows: filled });
        }
        // Later rows need prefixes of at most this many points, leaving one point for
        // each segment still to come.
        let longest = count - (clusters - segment_count);
        let mut row = Row {
            best: vec![f64::INFINITY; count + 1],
            last_starts: vec![0; count + 1],
        };
        let previous = rows.last().expect("the first row is there");
        row.fill(
            costs,
            &previous.best,
            segment_count..=longest,
            segment_count - 1..=longest - 1,
        );
        rows.push(row);
    }

    let mut starts = vec![0; clusters];
    let mut end = count;
    for (start, row) in starts.iter_mut().zip(&rows).rev() {
        *start = row.last_starts[end];
        end = *start;
    }
    Ok(starts)
}

/// The programme stopped before it filled every row.
struct Stopped {
    /// The rows it filled after the first.
    rows: u64,
}

/// One row of the programme, for a fixed number of segments, indexed by prefix length.
struct Row {
    /// The least cost of splitting each prefix into the row's segments, or infinity
    /// where the row has no value.
    best: Vec<f64>,
    /// The start of the last segment in a split of least cost.
    last_starts: Vec<usize>,
}

impl Row {
    /// Fills the prefixes in `ends` from the previous row's least costs `previous`,
    /// knowing that the best start of each last segment lies in `starts`.
    ///
    /// It finds the best start for the middle prefix, the lowest on ties, and then
    /// searches the shorter prefixes only up to it and the longer ones only from it.
    fn fill(
        &mut self,
        costs: &SegmentCosts,
        previous: &[f64],
        ends: RangeInclusive<usize>,
        starts: RangeInclusive<usize>,
    ) {
        let (first_end, last_end) = ends.into_inner();
        if first_end > last_end {
            return;
        }
        let end = first_end + (last_end - first_end) / 2;
        let (first_start, last_start) = starts.into_inner();
        let mut best = f64::INFINITY;
        let mut best_start = first_start;
        let last_candidate = last_start.min(end - 1);
        for (start, &prefix_cost) in previous[..=last_candidate].iter().enumerate().skip(first_start) {
            let cost = prefix_cost + costs.sse(start, end);
            if cost < best {
                best = cost;
                best_start = start;
            }
        }
        self.best[end] = best;
        self.last_starts[end] = best_start;
        if end > first_end {
            self.fill(costs, previous, first_end..=end - 1, first_start..=best_start);
        }
        self.fill(costs, previous, end + 1..=last_end, best_start..=last_start);
    }
}

/// Prefix sums of the sorted points, centred on the middle one, and of their squares,
/// in double-double arithmetic, from which the SSE of any segment of sorted points takes
/// constant time.
struct SegmentCosts {
    sums: Vec<DoubleDouble>,
    squares: Vec<DoubleDouble>,
}

impl SegmentCosts {
    /// Sums the `sorted` values, of which there is at least one. Returns
    /// [`NumericRangeError`] unless n times the sum of squares stays finite with room
    /// to spare, which bounds every intermediate value of [`sse`](Self::sse).
    fn new(sorted: &[f64]) -> Result<Self, NumericRangeError> {
        let centre = sorted[sorted.len() / 2];
        let mut sums = Vec::with_capacity(sorted.len() + 1);
        let mut squares = Vec::with_capacity(sorted.len() + 1);
        let (mut sum, mut square_sum) = (DoubleDouble::ZERO, DoubleDouble::ZERO);
        sums.push(sum);
        squares.push(square_sum);
        for &value in sorted {
            let centred = value - centre;
            sum = sum + DoubleDouble::from(centred);
            square_sum = square_sum + DoubleDouble::product(centred, centred);
            sums.push(sum);
            squares.push(square_sum);
        }
        let headroom = 4.0 * sorted.len() as f64 * square_sum.to_f64();
        if !headroom.is_finite() {
            return Err(NumericRangeError);
        }
        Ok(Self { sums, squares })
    }

    fn point_count(&self) -> usize {
        self.sums.len() - 1
    }

    /// Returns the SSE of the sorted points `start..end`, a non-empty segment, from
    /// m · SSE = m · Σy² − (Σy)² over its m centred values y.
    fn sse(&self, start: usize, end: usize) -> f64 {
        let count = (end - start) as f64;
        let sum = self.sums[end] - self.sums[start];
        let squares = self.squares[end] - self.squares[start];
        let scaled = squares * DoubleDouble::from(count) - sum * sum;
        // Rounding can leave a segment of equal values slightly below zero.
        (scaled.to_f64() / count).max(0.0)
    }
}

/// The reason [`solve`] gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KMeans1dError {
    /// The points have `dimension` coordinates rather than one.
    NotOneDimensional { dimension: usize },
    /// The points are too far apart for the segment costs or the SSE to stay finite.
    NumericRange(NumericRangeError),
}

impl From<NumericRangeError> for KMeans1dError {
    fn from(error: NumericRangeError) -> Self {
        Self::NumericRange(error)
    }
}

impl Display for KMeans1dError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOneDimensional { dimension } => write!(
                formatter,
                "the points have {dimension} dimensions, but exact k-means takes one"
            ),
            Self::NumericRange(error) => error.fmt(formatter),
        }
    }
}

impl Error for KMeans1dError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NotOneDimensional { .. } => None,
            Self::NumericRange(error) => Some(error),
        }
    }
}
