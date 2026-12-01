//! DBSCAN, density-based clustering with noise (solver `clustering.dbscan`), its
//! [`Instance`] of a dissimilarity matrix, `eps` and `min_points`, its
//! [`PlaneInstance`] of 2-D points, its [`Clustering`] result and the checkers.
//!
//! An object's neighbourhood is every object at dissimilarity at most `eps` from it, the
//! object itself included. A core object has at least `min_points` objects in its
//! neighbourhood. Clusters are the connected components of the core objects, two core
//! objects being joined when they are neighbours. Each other object in the neighbourhood
//! of a core object is a border object, in the cluster of one such core object, and every
//! other object is noise (Ester et al., 1996). These are scikit-learn's `DBSCAN`
//! semantics, with `min_points` as its `min_samples`.
//!
//! [`solve`] labels the objects, and the checker, the
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation of [`Instance`],
//! confirms a labelling from the definitions alone. The cost is the number of noise
//! objects, a summary of the result that the definitions fix:
//!
//! ```
//! use campion_clustering::{Dissimilarity, dbscan};
//! use campion_clustering::dbscan::Instance;
//! use campion_core::SolutionChecker;
//!
//! // Objects at 0, 1, 2, 10 and 20 on a line.
//! #[rustfmt::skip]
//! let entries = [
//!     0_i64, 1, 2, 10, 20,
//!     1, 0, 1, 9, 19,
//!     2, 1, 0, 8, 18,
//!     10, 9, 8, 0, 10,
//!     20, 19, 18, 10, 0,
//! ];
//! let matrix = Dissimilarity::from_square(&entries, 5)?;
//! let instance = Instance::new(&matrix, 1, 2)?;
//! let report = dbscan::solve(&instance);
//!
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering.assignment().labels, [Some(0), Some(0), Some(0), None, None]);
//! assert_eq!(clustering.cost(), 2);
//! assert_eq!(instance.check(clustering), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! The clusters and the noise follow from the definitions; only the cluster of a border
//! object within `eps` of core objects of two clusters, and the clusters' numbering, are
//! choices. [`solve`] makes them as scikit-learn does, so that its labels match:
//!
//! - It visits the objects in index order. Each core object not yet labelled starts the
//!   next cluster, numbered from zero.
//! - It grows the cluster depth first from a stack. It labels the object it pops, unless
//!   it is already labelled, and if that object is a core object, pushes its unlabelled
//!   neighbours in index order. The object pushed last is popped first.
//!
//! So a border object goes to the first cluster that reaches it. The checker accepts any
//! border object's cluster that the definitions allow.
//!
//! Each range query scans a row of the matrix, so DBSCAN takes O(n²) time and O(n) extra
//! space. It runs to the end, because the result is fixed by the definitions.
//!
//! # Points in the plane
//!
//! A matrix holds n² entries, which limits [`Instance`] to tens of thousands of objects.
//! [`PlaneInstance`] instead takes 2-D points with their Euclidean distances, and
//! [`solve_plane`] finds each neighbourhood with a query of an
//! [`RTree`](campion_geometry::RTree) from `campion-geometry`, which takes O(n) space.
//! Its labels are those that [`solve`] gives over
//! [`Dissimilarity::from_points`] with [`Distance::Euclidean`](crate::Distance) and the
//! same `eps`, bit for bit:
//!
//! ```
//! use campion_clustering::dbscan::{Instance, PlaneInstance};
//! use campion_clustering::{Dissimilarity, Distance, Points, dbscan};
//!
//! let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 5.0, 5.0], 4, 2)?;
//! let plane = PlaneInstance::new(points.view(), 1.0, 3)?;
//! let report = dbscan::solve_plane(&plane);
//! let labels = &report.outcome.solution().unwrap().assignment().labels;
//! assert_eq!(labels, &[Some(0), Some(0), Some(0), None]);
//!
//! let matrix = Dissimilarity::from_points(points.view(), Distance::Euclidean)?;
//! let report = dbscan::solve(&Instance::new(&matrix, 1.0, 3)?);
//! assert_eq!(&report.outcome.solution().unwrap().assignment().labels, labels);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Cost, Outcome, Report, Solution, Statistics};

use crate::dissimilarity::Dissimilarity;
use crate::points::Coordinate;

mod check;
mod plane;

pub use check::Violation;
pub use plane::{PlaneInstance, PlaneInstanceError};

/// The neighbourhoods of the objects that DBSCAN clusters, which [`Instance`] and
/// [`PlaneInstance`] give from a matrix and from points.
trait Neighbourhoods {
    /// Returns the number of objects.
    fn object_count(&self) -> usize;

    /// Returns the neighbours of `object`, itself included, in index order.
    fn neighbours(&self, object: usize) -> impl Iterator<Item = usize> + '_;

    /// Returns whether `object` has at least `min_points` neighbours, itself included.
    fn is_core(&self, object: usize) -> bool;
}

/// Objects, given by their dissimilarities, with the radius and the count that make an
/// object a core object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    eps: C,
    min_points: usize,
}

impl<'a, C: Cost> Instance<'a, C> {
    /// Creates an instance over the objects of `dissimilarity` whose neighbourhoods have
    /// radius `eps`, which must be a valid cost and not negative, and whose core objects
    /// have at least `min_points` objects in their neighbourhoods, which must be at least
    /// one. An infinite `eps` makes every object a neighbour of every other.
    pub fn new(dissimilarity: &'a Dissimilarity<C>, eps: C, min_points: usize) -> Result<Self, InstanceError> {
        if !eps.is_valid() || eps < C::ZERO {
            return Err(InstanceError::InvalidEps);
        }
        if min_points == 0 {
            return Err(InstanceError::NoMinPoints);
        }
        Ok(Self {
            dissimilarity,
            eps,
            min_points,
        })
    }

    /// Returns the dissimilarities between the objects.
    pub fn dissimilarity(&self) -> &'a Dissimilarity<C> {
        self.dissimilarity
    }

    /// Returns the radius of a neighbourhood.
    pub fn eps(&self) -> C {
        self.eps
    }

    /// Returns the least number of objects, itself included, in a core object's
    /// neighbourhood.
    pub fn min_points(&self) -> usize {
        self.min_points
    }

    /// Returns whether `first` and `second` are neighbours: at dissimilarity at most
    /// `eps`. Every object is its own neighbour.
    fn are_neighbours(&self, first: usize, second: usize) -> bool {
        self.dissimilarity.dissimilarity(first, second) <= self.eps
    }
}

impl<C: Cost> Neighbourhoods for Instance<'_, C> {
    fn object_count(&self) -> usize {
        self.dissimilarity.object_count()
    }

    /// Scans the row of `object` in the matrix.
    fn neighbours(&self, object: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.dissimilarity.object_count()).filter(move |&other| self.are_neighbours(object, other))
    }

    fn is_core(&self, object: usize) -> bool {
        self.neighbours(object).nth(self.min_points - 1).is_some()
    }
}

/// A DBSCAN result: each object's cluster, or `None` for noise.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Clustering {
    /// The cluster of each object, numbered from zero, or `None` if it is noise.
    pub labels: Vec<Option<usize>>,
}

impl Clustering {
    /// Returns the number of noise objects.
    pub fn noise_count(&self) -> usize {
        self.labels.iter().filter(|label| label.is_none()).count()
    }
}

/// Labels the objects of `instance` with their clusters or as noise, as the
/// [module documentation](self) describes.
///
/// The result is [`Optimal`](Outcome::Optimal), because the definitions fix the clusters
/// and the noise, and its cost is the number of noise objects. The statistics count the
/// range queries as search nodes: one per object to find the core objects, and one per
/// core object to grow its cluster.
pub fn solve<C: Cost>(instance: &Instance<'_, C>) -> Report<i64, Clustering> {
    cluster(instance)
}

/// Labels the points of `instance` as [`solve`] labels the objects of a matrix
/// instance, finding each neighbourhood with a query of the instance's R-tree, as the
/// [module documentation](self#points-in-the-plane) describes.
pub fn solve_plane<T: Coordinate>(instance: &PlaneInstance<'_, T>) -> Report<i64, Clustering> {
    cluster(instance)
}

/// Labels the objects of `neighbourhoods`, with the result and statistics that [`solve`]
/// describes.
fn cluster(neighbourhoods: &impl Neighbourhoods) -> Report<i64, Clustering> {
    let start = Instant::now();
    let objects = neighbourhoods.object_count();
    let is_core: Vec<bool> = (0..objects).map(|object| neighbourhoods.is_core(object)).collect();
    let clustering = Clustering {
        labels: grow_clusters(neighbourhoods, &is_core),
    };
    let core_count = is_core.iter().filter(|&&is_core| is_core).count();
    let noise = noise_cost(&clustering);
    Report {
        outcome: Outcome::Optimal {
            solution: Solution::new(clustering, noise).expect("a count of objects is finite"),
            witness: (),
        },
        statistics: Statistics {
            nodes: (objects + core_count) as u64,
            elapsed: start.elapsed(),
        },
    }
}

/// Returns each object's cluster, or `None` for noise, growing each cluster from its
/// first core object depth first, as the [module documentation](self#rules) describes.
fn grow_clusters(neighbourhoods: &impl Neighbourhoods, is_core: &[bool]) -> Vec<Option<usize>> {
    let mut labels: Vec<Option<usize>> = vec![None; is_core.len()];
    let mut clusters = 0;
    let mut stack = Vec::new();
    for seed in 0..is_core.len() {
        if labels[seed].is_some() || !is_core[seed] {
            continue;
        }
        stack.push(seed);
        while let Some(object) = stack.pop() {
            if labels[object].is_some() {
                continue;
            }
            labels[object] = Some(clusters);
            if is_core[object] {
                stack.extend(
                    neighbourhoods
                        .neighbours(object)
                        .filter(|&neighbour| labels[neighbour].is_none()),
                );
            }
        }
        clusters += 1;
    }
    labels
}

/// Returns the number of noise objects of `clustering` as a cost.
pub(crate) fn noise_cost(clustering: &Clustering) -> i64 {
    i64::try_from(clustering.noise_count()).expect("a count of objects in memory fits in i64")
}

/// The reason an instance cannot be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// `eps` is NaN or negative.
    InvalidEps,
    /// `min_points` is zero.
    NoMinPoints,
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEps => write!(formatter, "eps is NaN or negative"),
            Self::NoMinPoints => write!(formatter, "min_points is zero"),
        }
    }
}

impl Error for InstanceError {}
