//! The k-medoids problem: an [`Instance`] of a dissimilarity matrix and a number of
//! clusters, its [`Clustering`] result, the initialisation methods and the checker.
//!
//! A clustering chooses k distinct objects as medoids and labels each object with a
//! medoid of least dissimilarity to it. Its cost is the sum, over the objects, of the
//! dissimilarity to their medoid. The checker, the
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation of [`Instance`],
//! confirms the medoids and labels and recomputes that sum from the matrix alone:
//!
//! ```
//! use campion_clustering::Dissimilarity;
//! use campion_clustering::kmedoids::{Clustering, Instance};
//! use campion_core::SolutionChecker;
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
//! let instance = Instance::new(&matrix, 2)?;
//!
//! let clustering = Clustering { medoids: vec![0, 2], labels: vec![0, 0, 1, 1] };
//! assert_eq!(instance.recompute_cost(&clustering), Ok(3));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Cost range
//!
//! An instance requires twice the sum, over the objects, of each object's largest
//! dissimilarity to be finite in the cost type. That sum bounds the cost of every
//! clustering, and twice it bounds every change in cost that a swap of medoids makes,
//! so the algorithms and the checker stay exact in `i64` and need no overflow errors.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::dissimilarity::Dissimilarity;

mod check;
mod initialisation;

pub use check::Violation;
pub(crate) use check::medoid_cost;
pub(crate) use initialisation::least_total_object;
pub use initialisation::{Initialisation, ParseInitialisationError, initial_medoids};

/// Objects, given by their dissimilarities, to split into a number of clusters around
/// medoids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    clusters: usize,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Creates an instance that splits the objects of `dissimilarity` into `clusters`
    /// clusters, of which there must be at least one and no more than there are objects.
    /// The dissimilarities must also be in the [range](self#cost-range) of the cost type.
    pub fn new(dissimilarity: &'a Dissimilarity<C>, clusters: usize) -> Result<Self, InstanceError> {
        if clusters == 0 {
            return Err(InstanceError::NoClusters);
        }
        let objects = dissimilarity.object_count();
        if clusters > objects {
            return Err(InstanceError::MoreClustersThanObjects { clusters, objects });
        }
        let cost_bound = largest_dissimilarity_sum(dissimilarity);
        if cost_bound.plus(cost_bound).is_infinite() {
            return Err(InstanceError::CostOutOfRange);
        }
        Ok(Self {
            dissimilarity,
            clusters,
        })
    }

    /// Returns the dissimilarities between the objects.
    pub fn dissimilarity(&self) -> &'a Dissimilarity<C> {
        self.dissimilarity
    }

    /// Returns the number of clusters, k.
    pub fn clusters(&self) -> usize {
        self.clusters
    }
}

/// Returns the sum, over the objects, of each object's largest dissimilarity, which is
/// infinite if the sum leaves the cost type's range.
fn largest_dissimilarity_sum<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>) -> C {
    let objects = dissimilarity.object_count();
    (0..objects)
        .map(|object| {
            (0..objects)
                .map(|other| dissimilarity.dissimilarity(object, other))
                .fold(C::ZERO, |largest, value| if value > largest { value } else { largest })
        })
        .fold(C::ZERO, Cost::plus)
}

/// A k-medoids result: the medoids and each object's cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Clustering {
    /// The k medoids, as object indices counted from zero.
    pub medoids: Vec<usize>,
    /// The cluster of each object: a position in `medoids`, in `0..k`.
    pub labels: Vec<usize>,
}

/// Labels each object with the position of its nearest medoid, the lowest position on
/// ties.
pub(crate) fn nearest_labels<C: Cost + Copy>(dissimilarity: &Dissimilarity<C>, medoids: &[usize]) -> Vec<usize> {
    (0..dissimilarity.object_count())
        .map(|object| {
            let mut nearest = 0;
            for (position, &medoid) in medoids.iter().enumerate().skip(1) {
                if dissimilarity.dissimilarity(object, medoid) < dissimilarity.dissimilarity(object, medoids[nearest]) {
                    nearest = position;
                }
            }
            nearest
        })
        .collect()
}

/// The reason an instance cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// The number of clusters is zero.
    NoClusters,
    /// There are more clusters than objects.
    MoreClustersThanObjects { clusters: usize, objects: usize },
    /// The dissimilarities are too large for the cost type, as the
    /// [module documentation](self#cost-range) describes.
    CostOutOfRange,
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClusters => write!(formatter, "the number of clusters is zero"),
            Self::MoreClustersThanObjects { clusters, objects } => {
                write!(formatter, "{clusters} clusters are more than the {objects} objects")
            }
            Self::CostOutOfRange => write!(
                formatter,
                "the dissimilarities are too large for the cost type to hold every clustering's cost"
            ),
        }
    }
}

impl Error for InstanceError {}
