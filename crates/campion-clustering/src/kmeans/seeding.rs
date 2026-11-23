//! The choice of initial centres for the k-means algorithms.
//!
//! Each method picks k distinct points as centres and is deterministic for a seed:
//!
//! ```
//! use campion_clustering::Points;
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::kmeans::seeding::{Seeding, initial_centres};
//!
//! let points = Points::new(vec![0.0, 1.0, 10.0, 11.0], 4, 1)?;
//! let instance = Instance::new(points.view(), 2)?;
//! let centres = initial_centres(&instance, Seeding::KMeansPlusPlus, 7)?;
//! assert_eq!(centres.len(), 2);
//! assert_ne!(centres[0], centres[1]);
//! assert_eq!(centres, initial_centres(&instance, Seeding::KMeansPlusPlus, 7)?);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Each method has a name, which the command line, benchmark options and run records
//! use: `uniform`, `k-means++` and `greedy-k-means++`.
//!
//! A caller can also choose the initial centres itself, as [`Centres`], which Lloyd's and
//! Hamerly's `solve_from` start from.
//!
//! ```
//! use campion_clustering::kmeans::seeding::Seeding;
//!
//! assert_eq!("k-means++".parse(), Ok(Seeding::KMeansPlusPlus));
//! assert_eq!(Seeding::GreedyKMeansPlusPlus.to_string(), "greedy-k-means++");
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::str::FromStr;

use campion_random::SplitMix64;

use super::kernel::squared_distance;
use super::{Instance, NumericRangeError};
use crate::points::{Coordinate, PointsView};
use crate::random::{distinct_indices, index_below, unit_f64};

/// A method of choosing initial centres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seeding {
    /// k points uniformly at random, without replacement.
    Uniform,
    /// k-means++ (Arthur and Vassilvitskii, SODA 2007): the first centre uniformly at
    /// random, and each further one with a chance proportional to its squared distance
    /// to the nearest centre chosen so far.
    KMeansPlusPlus,
    /// Greedy k-means++, as in scikit-learn: at each step after the first, 2 + ⌊ln k⌋
    /// candidates drawn as by k-means++, of which it keeps the one that leaves the least
    /// total squared distance to the nearest centre, the first drawn on ties.
    GreedyKMeansPlusPlus,
}

impl Seeding {
    const ALL: [Self; 3] = [Self::Uniform, Self::KMeansPlusPlus, Self::GreedyKMeansPlusPlus];

    /// Returns the method's name.
    fn name(self) -> &'static str {
        match self {
            Self::Uniform => "uniform",
            Self::KMeansPlusPlus => "k-means++",
            Self::GreedyKMeansPlusPlus => "greedy-k-means++",
        }
    }
}

impl Display for Seeding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.name())
    }
}

impl FromStr for Seeding {
    type Err = ParseSeedingError;

    /// Parses a method's name, which must match exactly.
    fn from_str(name: &str) -> Result<Self, ParseSeedingError> {
        Self::ALL
            .into_iter()
            .find(|seeding| seeding.name() == name)
            .ok_or_else(|| ParseSeedingError { name: name.to_owned() })
    }
}

/// The error of parsing a name that is not a seeding method's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseSeedingError {
    /// The name that was given.
    pub name: String,
}

impl Display for ParseSeedingError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "'{}' is not a seeding; use uniform, k-means++ or greedy-k-means++",
            self.name
        )
    }
}

impl Error for ParseSeedingError {}

/// Initial centres that the caller chose: k distinct point indices of an instance, the
/// first index giving the first centroid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Centres {
    indices: Vec<usize>,
    point_count: usize,
}

impl Centres {
    /// Checks that `indices` are k distinct points of `instance`, for its k.
    pub fn new<T: Coordinate>(instance: &Instance<'_, T>, indices: Vec<usize>) -> Result<Self, CentresError> {
        if indices.len() != instance.clusters() {
            return Err(CentresError::WrongCount {
                given: indices.len(),
                clusters: instance.clusters(),
            });
        }
        let point_count = instance.points().point_count();
        let mut is_centre = vec![false; point_count];
        for &index in &indices {
            if index >= point_count {
                return Err(CentresError::OutOfRange {
                    index,
                    points: point_count,
                });
            }
            if is_centre[index] {
                return Err(CentresError::Repeated { index });
            }
            is_centre[index] = true;
        }
        Ok(Self { indices, point_count })
    }

    /// Returns the point indices, the first centroid's first.
    pub fn indices(&self) -> &[usize] {
        &self.indices
    }

    /// Returns whether these centres were chosen for an instance with the point count and
    /// number of clusters of `instance`.
    pub(crate) fn fits<T: Coordinate>(&self, instance: &Instance<'_, T>) -> bool {
        self.point_count == instance.points().point_count() && self.indices.len() == instance.clusters()
    }
}

/// The reason that point indices are not initial [`Centres`] of an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CentresError {
    /// The number of indices is not the number of clusters.
    WrongCount { given: usize, clusters: usize },
    /// An index is not that of a point.
    OutOfRange { index: usize, points: usize },
    /// An index appears twice.
    Repeated { index: usize },
}

impl Display for CentresError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongCount { given, clusters } => {
                write!(formatter, "{given} initial centres for {clusters} clusters")
            }
            Self::OutOfRange { index, points } => {
                write!(formatter, "initial centre {index} is not one of the {points} points")
            }
            Self::Repeated { index } => write!(formatter, "initial centre {index} appears twice"),
        }
    }
}

impl Error for CentresError {}

/// Returns k distinct point indices as initial centres, in the order chosen.
///
/// The squared distances that weight the k-means++ draws are computed in the coordinate
/// type and summed in `f64` in point order. A point at distance zero from the chosen
/// centres, the chosen centres included, is never drawn while some point is farther.
/// When every point is at distance zero, as with identical coordinates, the next centre
/// is drawn uniformly from the points not yet chosen. Returns [`NumericRangeError`] if a
/// distance or a total is not finite.
pub fn initial_centres<T: Coordinate>(
    instance: &Instance<'_, T>,
    seeding: Seeding,
    seed: u64,
) -> Result<Vec<usize>, NumericRangeError> {
    let mut random = SplitMix64::new(seed);
    match seeding {
        Seeding::Uniform => Ok(distinct_indices(
            &mut random,
            instance.points().point_count(),
            instance.clusters(),
        )),
        Seeding::KMeansPlusPlus => k_means_plus_plus(instance, 1, &mut random),
        Seeding::GreedyKMeansPlusPlus => {
            let trials = 2 + (instance.clusters() as f64).ln().floor() as usize;
            k_means_plus_plus(instance, trials, &mut random)
        }
    }
}

/// Runs k-means++ with `trials` candidates per step after the first, which is plain
/// k-means++ for one trial.
fn k_means_plus_plus<T: Coordinate>(
    instance: &Instance<'_, T>,
    trials: usize,
    random: &mut SplitMix64,
) -> Result<Vec<usize>, NumericRangeError> {
    let points = instance.points();
    let point_count = points.point_count();
    let first = index_below(random, point_count);
    let mut centres = vec![first];
    let mut is_centre = vec![false; point_count];
    is_centre[first] = true;
    let mut weights = vec![f64::INFINITY; point_count];
    lower_weights(&mut weights, points, first)?;
    while centres.len() < instance.clusters() {
        let total = finite_sum(&weights)?;
        let centre = if total == 0.0 {
            uniform_unchosen(&is_centre, random)
        } else if trials == 1 {
            weighted_draw(&weights, total, random)
        } else {
            best_candidate(&weights, total, points, trials, random)?
        };
        centres.push(centre);
        is_centre[centre] = true;
        lower_weights(&mut weights, points, centre)?;
    }
    Ok(centres)
}

/// Draws `trials` candidates by their weights, whose sum `total` must be positive, and
/// returns the first that leaves the least total weight.
fn best_candidate<T: Coordinate>(
    weights: &[f64],
    total: f64,
    points: PointsView<'_, T>,
    trials: usize,
    random: &mut SplitMix64,
) -> Result<usize, NumericRangeError> {
    let mut best: Option<(usize, f64)> = None;
    for _ in 0..trials {
        let candidate = weighted_draw(weights, total, random);
        let mut lowered = weights.to_vec();
        lower_weights(&mut lowered, points, candidate)?;
        let potential = finite_sum(&lowered)?;
        if best.is_none_or(|(_, least)| potential < least) {
            best = Some((candidate, potential));
        }
    }
    let (candidate, _) = best.expect("there is at least one trial");
    Ok(candidate)
}

/// Lowers each point's weight to its squared distance to `centre` where that is less.
fn lower_weights<T: Coordinate>(
    weights: &mut [f64],
    points: PointsView<'_, T>,
    centre: usize,
) -> Result<(), NumericRangeError> {
    let centre = points.point(centre);
    for (index, weight) in weights.iter_mut().enumerate() {
        let distance = squared_distance(points.point(index), centre).to_f64();
        if !distance.is_finite() {
            return Err(NumericRangeError);
        }
        *weight = weight.min(distance);
    }
    Ok(())
}

/// Returns the sum of `weights` in point order, if it is finite.
fn finite_sum(weights: &[f64]) -> Result<f64, NumericRangeError> {
    let total: f64 = weights.iter().sum();
    if total.is_finite() {
        Ok(total)
    } else {
        Err(NumericRangeError)
    }
}

/// Returns the first index whose running weight sum exceeds a uniform draw below
/// `total`, the weights' sum in point order. If rounding leaves none, it returns the
/// last index of positive weight. Either way the weight is positive.
fn weighted_draw(weights: &[f64], total: f64, random: &mut SplitMix64) -> usize {
    let threshold = unit_f64(random) * total;
    let mut running = 0.0;
    for (index, &weight) in weights.iter().enumerate() {
        running += weight;
        if running > threshold {
            return index;
        }
    }
    weights
        .iter()
        .rposition(|&weight| weight > 0.0)
        .expect("a positive total has a positive weight")
}

/// Draws uniformly from the indices that are not yet centres.
fn uniform_unchosen(is_centre: &[bool], random: &mut SplitMix64) -> usize {
    let unchosen = is_centre.iter().filter(|&&is_centre| !is_centre).count();
    let pick = index_below(random, unchosen);
    is_centre
        .iter()
        .enumerate()
        .filter(|&(_, &is_centre)| !is_centre)
        .nth(pick)
        .map(|(index, _)| index)
        .expect("there are fewer centres than points")
}
