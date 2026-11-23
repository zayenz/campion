//! Gonzalez's farthest-first traversal for k-center (solver `clustering.gonzalez`).
//!
//! From a start object, it repeatedly makes the object farthest from every centre so far
//! a centre, until there are k (Gonzalez, 1985). The object it would choose next is at
//! the radius r from every centre, and the centres were each chosen at least that far
//! from the ones before, so these k + 1 objects are pairwise at least r apart. In a
//! metric that makes the optimum at least r/2, so the radius is at most twice the
//! optimum. The result is [`Feasible`](campion_core::Outcome::Feasible), with that
//! [lower bound](crate::kcenter#lower-bounds) and its [`Separation`] when the matrix is
//! known to be a metric:
//!
//! ```
//! use campion_clustering::kcenter::Instance;
//! use campion_clustering::{Dissimilarity, gonzalez};
//! use campion_core::SolutionChecker;
//!
//! // Objects at 0, 1, 10 and 12 on a line, which is a metric.
//! #[rustfmt::skip]
//! let entries = [
//!     0, 1, 10, 12,
//!     1, 0, 9, 11,
//!     10, 9, 0, 2,
//!     12, 11, 2, 0,
//! ];
//! let matrix = Dissimilarity::from_square(&entries, 4)?.declare_metric();
//! let instance = Instance::new(&matrix, 2)?;
//! let report = gonzalez::solve(&instance, gonzalez::Options::default())?;
//!
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering.assignment().centres, [0, 3]);
//! assert_eq!(clustering.cost(), 2);
//! assert_eq!(instance.check(clustering), Ok(()));
//! // Objects 0, 3 and 2 are pairwise at least 2 apart, so the optimum is at least 1.
//! assert_eq!(report.outcome.bound(), Some(1));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! - The farthest object is the one of greatest dissimilarity to its nearest centre,
//!   among those that are not centres, the lowest index first on ties.
//! - Each object is labelled with its nearest centre, the lowest position on ties.
//!
//! The traversal takes O(n·k) time. It runs to the end whatever the limits, because
//! fewer than k centres would not be a solution.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Bound, Outcome, Report, Solution, Statistics};
use campion_random::SplitMix64;

use crate::dissimilarity::Dissimilarity;
use crate::kcenter::{Clustering, HalfUp, Instance, Separation, radius};
use crate::random::index_below;

/// The configuration of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// The first centre.
    pub start: Start,
}

/// How to choose the first centre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// The given object.
    Object(usize),
    /// An object chosen uniformly at random from the seed.
    Random { seed: u64 },
}

impl Default for Start {
    /// Object 0.
    fn default() -> Self {
        Self::Object(0)
    }
}

/// Runs the farthest-first traversal on `instance`, as the
/// [module documentation](self) describes.
///
/// The statistics count the centres chosen as search nodes. The radius is the largest
/// dissimilarity of an object to its centre, as the checker computes it. A matrix not
/// known to be a metric, or k = n, where no object is left to separate, gets no bound.
///
/// A start object that is not an object's index is [`StartOutOfRange`].
pub fn solve<C: HalfUp>(
    instance: &Instance<'_, C>,
    options: Options,
) -> Result<Report<C, Clustering, Separation<C>>, StartOutOfRange> {
    let start = Instant::now();
    let dissimilarity = instance.dissimilarity();
    let first = first_centre(options.start, dissimilarity.object_count())?;
    let mut traversal = Traversal::new(dissimilarity, first);
    while traversal.centres.len() < instance.clusters() {
        let farthest = traversal.farthest().expect("k is at most n, so an object is left");
        traversal.add_centre(farthest);
    }
    let bound = if dissimilarity.is_metric() {
        traversal.separation().map(|separation| Bound {
            value: separation.lower_bound(),
            witness: separation,
        })
    } else {
        None
    };
    let Traversal { centres, labels, .. } = traversal;
    let radius = radius(dissimilarity, &centres, &labels);
    let solution =
        Solution::new(Clustering { centres, labels }, radius).expect("a radius is a matrix entry, which is finite");
    Ok(Report {
        outcome: Outcome::Feasible { solution, bound },
        statistics: Statistics {
            nodes: instance.clusters() as u64,
            elapsed: start.elapsed(),
        },
    })
}

/// Returns the object that `start` chooses among `objects`.
fn first_centre(start: Start, objects: usize) -> Result<usize, StartOutOfRange> {
    match start {
        Start::Object(object) if object < objects => Ok(object),
        Start::Object(object) => Err(StartOutOfRange { object, objects }),
        Start::Random { seed } => Ok(index_below(&mut SplitMix64::new(seed), objects)),
    }
}

/// The centres chosen so far, with each object's nearest centre and its dissimilarity.
struct Traversal<'a, C> {
    dissimilarity: &'a Dissimilarity<C>,
    centres: Vec<usize>,
    /// The position in `centres` of each object's nearest centre.
    labels: Vec<usize>,
    /// Each object's dissimilarity to its nearest centre, which never grows.
    nearest: Vec<C>,
    is_centre: Vec<bool>,
}

impl<'a, C: HalfUp> Traversal<'a, C> {
    /// Starts with `first` as the only centre.
    fn new(dissimilarity: &'a Dissimilarity<C>, first: usize) -> Self {
        let objects = dissimilarity.object_count();
        let mut is_centre = vec![false; objects];
        is_centre[first] = true;
        Self {
            dissimilarity,
            centres: vec![first],
            labels: vec![0; objects],
            nearest: (0..objects)
                .map(|object| dissimilarity.dissimilarity(object, first))
                .collect(),
            is_centre,
        }
    }

    /// Returns the object, not a centre, farthest from its nearest centre, the lowest
    /// index first on ties, or `None` if every object is a centre.
    fn farthest(&self) -> Option<usize> {
        let mut farthest: Option<usize> = None;
        for object in (0..self.nearest.len()).filter(|&object| !self.is_centre[object]) {
            if farthest.is_none_or(|farthest| self.nearest[object] > self.nearest[farthest]) {
                farthest = Some(object);
            }
        }
        farthest
    }

    /// Makes `object` a centre, and relabels the objects nearer to it than to their
    /// centre so far.
    fn add_centre(&mut self, object: usize) {
        let position = self.centres.len();
        self.centres.push(object);
        self.is_centre[object] = true;
        for other in 0..self.nearest.len() {
            let distance = self.dissimilarity.dissimilarity(other, object);
            if distance < self.nearest[other] {
                self.nearest[other] = distance;
                self.labels[other] = position;
            }
        }
    }

    /// Returns the centres and the object the traversal would choose next, which are
    /// pairwise at least that object's distance to its nearest centre apart, or `None`
    /// if every object is a centre.
    ///
    /// Each centre was the farthest object when chosen, and no object's distance to its
    /// nearest centre has grown since, so each is at least that far from the centres
    /// before it.
    fn separation(&self) -> Option<Separation<C>> {
        let next = self.farthest()?;
        let mut objects = self.centres.clone();
        objects.push(next);
        Some(Separation {
            objects,
            distance: self.nearest[next],
        })
    }
}

/// The start object `object` is not below the instance's `objects`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartOutOfRange {
    /// The start object.
    pub object: usize,
    /// The objects of the instance.
    pub objects: usize,
}

impl Display for StartOutOfRange {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the start object {} is not among the {} objects",
            self.object, self.objects
        )
    }
}

impl Error for StartOutOfRange {}
