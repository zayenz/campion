//! The k-center problem: an [`Instance`] of a dissimilarity matrix and a number of
//! clusters, its [`Clustering`] result, the [`Separation`] that certifies a lower bound
//! in a metric, and the checkers of both.
//!
//! A clustering chooses k distinct objects as centres and labels each object with a
//! centre of least dissimilarity to it. Its cost, the radius, is the largest
//! dissimilarity of an object to its centre. The checker, the
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation of [`Instance`],
//! confirms the centres and labels and recomputes the radius from the matrix alone:
//!
//! ```
//! use campion_clustering::Dissimilarity;
//! use campion_clustering::kcenter::{Clustering, Instance};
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
//! let clustering = Clustering { centres: vec![0, 2], labels: vec![0, 0, 1, 1] };
//! assert_eq!(instance.recompute_cost(&clustering), Ok(2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Lower bounds
//!
//! If k + 1 objects are pairwise at least r apart, two of them share a centre in every
//! clustering, and in a metric the triangle inequality puts one of the two at least r/2
//! from that centre. So the optimal radius of a [metric](Dissimilarity::is_metric)
//! matrix is at least r/2, and for `i64` at least ⌈r/2⌉, which [`HalfUp`] computes. A
//! [`Separation`] holds such objects and r, and [`Instance::check_bound`] confirms a
//! bound that one certifies. A matrix not known to be a metric certifies nothing.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::dissimilarity::Dissimilarity;

mod check;

pub(crate) use check::radius;
pub use check::{BoundViolation, Violation};

/// Objects, given by their dissimilarities, to split into a number of clusters around
/// centres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    clusters: usize,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Creates an instance that splits the objects of `dissimilarity` into `clusters`
    /// clusters, of which there must be at least one and no more than there are objects.
    pub fn new(dissimilarity: &'a Dissimilarity<C>, clusters: usize) -> Result<Self, InstanceError> {
        if clusters == 0 {
            return Err(InstanceError::NoClusters);
        }
        let objects = dissimilarity.object_count();
        if clusters > objects {
            return Err(InstanceError::MoreClustersThanObjects { clusters, objects });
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

/// A k-center result: the centres and each object's cluster.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Clustering {
    /// The k centres, as object indices counted from zero.
    pub centres: Vec<usize>,
    /// The cluster of each object: a position in `centres`, in `0..k`.
    pub labels: Vec<usize>,
}

/// k + 1 objects that are pairwise at least `distance` apart, which certify a lower
/// bound on the optimal radius of a metric instance, as the
/// [module documentation](self#lower-bounds) describes.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Separation<C> {
    /// The objects, as indices counted from zero.
    pub objects: Vec<usize>,
    /// The least dissimilarity that the certificate claims between any two of them.
    pub distance: C,
}

impl<C: HalfUp> Separation<C> {
    /// Returns the lower bound that this separation certifies in a metric: half its
    /// distance, rounded up for `i64`.
    pub fn lower_bound(&self) -> C {
        self.distance.half_up()
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for i64 {}
    impl Sealed for f64 {}
}

/// A cost type with half of each cost rounded up to a value of the type: exactly half
/// for `f64`, and ⌈c/2⌉ for `i64`, the least integer an integer radius at least c/2 can
/// be.
///
/// ```
/// use campion_clustering::kcenter::HalfUp;
///
/// assert_eq!(7_i64.half_up(), 4);
/// assert_eq!(8_i64.half_up(), 4);
/// assert_eq!(7.0_f64.half_up(), 3.5);
/// ```
pub trait HalfUp: Cost + Copy + sealed::Sealed {
    /// Returns half of this cost, rounded up. Infinity stays infinity.
    fn half_up(self) -> Self;
}

impl HalfUp for i64 {
    fn half_up(self) -> Self {
        if self.is_infinite() {
            return self;
        }
        // Written so that no step overflows.
        self.div_euclid(2) + self.rem_euclid(2)
    }
}

impl HalfUp for f64 {
    fn half_up(self) -> Self {
        self / 2.0
    }
}

/// The reason an instance cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// The number of clusters is zero.
    NoClusters,
    /// There are more clusters than objects.
    MoreClustersThanObjects { clusters: usize, objects: usize },
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClusters => write!(formatter, "the number of clusters is zero"),
            Self::MoreClustersThanObjects { clusters, objects } => {
                write!(formatter, "{clusters} clusters are more than the {objects} objects")
            }
        }
    }
}

impl Error for InstanceError {}
