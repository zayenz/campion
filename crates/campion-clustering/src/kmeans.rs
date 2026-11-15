//! The k-means problem: an [`Instance`] of points and a number of clusters, its
//! [`Clustering`] result, the seeding methods and the checker.
//!
//! A clustering gives each point a label in `0..k`. Its cost is the partition SSE: the
//! sum of squared Euclidean distances from each point to the mean of its cluster,
//! recomputed from the labels and the points alone, in `f64`. The mean squared error is
//! SSE / n. The checker, the [`SolutionChecker`](campion_core::SolutionChecker)
//! implementation of [`Instance`], confirms a claimed cost this way without trusting
//! the solver that found it.
//!
//! # Numeric range
//!
//! Finite coordinates can still carry the arithmetic past the end of its type: a squared
//! distance in the coordinate type, a cluster sum, a seeding weight total or the
//! reported SSE in `f64`. A solver then returns [`NumericRangeError`] rather than a
//! cost it cannot represent. This is apart from [`PointsError`](crate::PointsError),
//! which rejects coordinates that are not finite to begin with.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::points::{Coordinate, PointsView};

mod check;
pub(crate) mod kernel;
pub mod seeding;

pub use check::Violation;
pub(crate) use check::partition_sse;

/// Points to split into a number of clusters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<'a, T> {
    points: PointsView<'a, T>,
    clusters: usize,
}

impl<'a, T: Coordinate> Instance<'a, T> {
    /// Creates an instance that splits `points` into `clusters` clusters, of which there
    /// must be at least one and no more than there are points.
    pub fn new(points: PointsView<'a, T>, clusters: usize) -> Result<Self, InstanceError> {
        if clusters == 0 {
            return Err(InstanceError::NoClusters);
        }
        if clusters > points.point_count() {
            return Err(InstanceError::MoreClustersThanPoints {
                clusters,
                points: points.point_count(),
            });
        }
        Ok(Self { points, clusters })
    }

    /// Returns the points.
    pub fn points(&self) -> PointsView<'a, T> {
        self.points
    }

    /// Returns the number of clusters, k.
    pub fn clusters(&self) -> usize {
        self.clusters
    }
}

/// A k-means result: a label per point and the algorithm's trained centroids.
///
/// The cost of a clustering depends on its labels alone. The trained centroids are what
/// the algorithm ended with. For Lloyd's algorithm they are the means of the clusters,
/// up to rounding, but other algorithms may end with centroids that are not.
#[derive(Debug, Clone, PartialEq)]
pub struct Clustering<T> {
    /// The cluster of each point, in `0..k`.
    pub labels: Vec<usize>,
    /// The trained centroids, k × d coordinates row-major, the first centroid first.
    pub centroids: Vec<T>,
}

/// The work of the final assignment pass of mini-batch k-means or e-means, which runs
/// after training whatever the limits, so that every point has a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct FinalPass {
    /// The points assigned, which is every point.
    pub rows: usize,
}

/// The reason an instance cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// The number of clusters is zero.
    NoClusters,
    /// There are more clusters than points.
    MoreClustersThanPoints { clusters: usize, points: usize },
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClusters => write!(formatter, "the number of clusters is zero"),
            Self::MoreClustersThanPoints { clusters, points } => {
                write!(formatter, "{clusters} clusters are more than the {points} points")
            }
        }
    }
}

impl Error for InstanceError {}

/// A squared distance, a cluster sum, a seeding weight total or the reported SSE left
/// the finite range of its type, as [the module documentation](self#numeric-range)
/// describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumericRangeError;

impl Display for NumericRangeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the points are too far apart for the arithmetic to stay finite"
        )
    }
}

impl Error for NumericRangeError {}
