use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Direction, SolutionChecker};

use super::{Clustering, Instance, NumericRangeError};
use crate::points::{Coordinate, PointsView};

/// Confirms that a clustering labels every point with a cluster and has k × d
/// centroids, and returns its partition SSE.
///
/// The cost comes from the labels and the points alone, by the one computation that
/// the solvers also use for the cost they report, so a correct solver's cost agrees
/// exactly. The centroids' values do not affect it. An empty cluster contributes
/// nothing.
impl<T: Coordinate> SolutionChecker for Instance<'_, T> {
    type Cost = f64;
    type Assignment = Clustering<T>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, clustering: &Clustering<T>) -> Result<f64, Violation> {
        let points = self.points();
        if clustering.labels.len() != points.point_count() {
            return Err(Violation::WrongLabelCount {
                expected: points.point_count(),
                actual: clustering.labels.len(),
            });
        }
        if let Some((point, &label)) = clustering
            .labels
            .iter()
            .enumerate()
            .find(|&(_, &label)| label >= self.clusters())
        {
            return Err(Violation::LabelOutOfRange { point, label });
        }
        let centroid_length = self.clusters() * points.dimension();
        if clustering.centroids.len() != centroid_length {
            return Err(Violation::WrongCentroidLength {
                expected: centroid_length,
                actual: clustering.centroids.len(),
            });
        }
        partition_sse(points, &clustering.labels, self.clusters())
            .map_err(|NumericRangeError| Violation::CostOutOfRange)
    }
}

/// Returns the partition SSE of `labels`, the cost of every k-means clustering.
///
/// It takes two passes in point order: the first sums each cluster's coordinates in
/// `f64` and divides by its size, and the second adds up each point's squared
/// deviation from its cluster's mean in `f64`, axis by axis. An empty cluster
/// contributes nothing. Returns [`NumericRangeError`] if a sum or the SSE is not finite.
///
/// The labels must number one per point, each below `clusters`.
pub(crate) fn partition_sse<T: Coordinate>(
    points: PointsView<'_, T>,
    labels: &[usize],
    clusters: usize,
) -> Result<f64, NumericRangeError> {
    let dimension = points.dimension();
    let mut means = vec![0.0; clusters * dimension];
    let mut sizes = vec![0_usize; clusters];
    for (point, &label) in zip(points.coordinates().chunks_exact(dimension), labels) {
        sizes[label] += 1;
        for (sum, coordinate) in zip(&mut means[label * dimension..], point) {
            *sum += coordinate.to_f64();
        }
    }
    for (mean, &size) in zip(means.chunks_exact_mut(dimension), &sizes) {
        if size > 0 {
            mean.iter_mut().for_each(|coordinate| *coordinate /= size as f64);
        }
    }
    if means.iter().any(|mean| !mean.is_finite()) {
        return Err(NumericRangeError);
    }
    let mut sse = 0.0;
    for (point, &label) in zip(points.coordinates().chunks_exact(dimension), labels) {
        for (coordinate, mean) in zip(point, &means[label * dimension..]) {
            let deviation = coordinate.to_f64() - mean;
            sse += deviation * deviation;
        }
    }
    if !sse.is_finite() {
        return Err(NumericRangeError);
    }
    Ok(sse)
}

/// The reason a clustering is not a solution of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There are `actual` labels rather than one per point.
    WrongLabelCount { expected: usize, actual: usize },
    /// The label of `point` is not below the number of clusters.
    LabelOutOfRange { point: usize, label: usize },
    /// There are `actual` centroid coordinates rather than k × d.
    WrongCentroidLength { expected: usize, actual: usize },
    /// The partition SSE is not finite in `f64`.
    CostOutOfRange,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLabelCount { expected, actual } => {
                write!(formatter, "there are {actual} labels rather than {expected}")
            }
            Self::LabelOutOfRange { point, label } => {
                write!(formatter, "point {point} has label {label}, which is not a cluster")
            }
            Self::WrongCentroidLength { expected, actual } => {
                write!(
                    formatter,
                    "there are {actual} centroid coordinates rather than {expected}"
                )
            }
            Self::CostOutOfRange => write!(formatter, "the partition SSE is not finite"),
        }
    }
}

impl Error for Violation {}
