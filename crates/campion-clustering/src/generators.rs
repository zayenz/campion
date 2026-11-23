//! Seeded point and dissimilarity generators, shared by tests and benchmarks, behind the
//! `generators` feature.
//!
//! The same parameters and seed give the same output on every platform and in every
//! release, so benchmark manifests can pin them by checksum. The generators carry their
//! own small random number generator and use only additions and multiplications in
//! `f64`, whose results IEEE 754 fixes, before rounding to the coordinate type. So the
//! normal deviates are the Irwin-Hall sum of twelve uniform draws minus six: close to a
//! standard normal and bounded by ±6, without the logarithms and cosines whose last bit
//! varies between platforms.
//!
//! ```
//! use campion_clustering::generators::{GaussianMixture, gaussian_mixture};
//!
//! let mixture = GaussianMixture {
//!     points: 9,
//!     dimension: 2,
//!     clusters: 3,
//!     centre_range: 100.0,
//!     deviation: 1.0,
//!     seed: 42,
//! };
//! let points = gaussian_mixture::<f64>(&mixture)?;
//! assert_eq!(points.view().point_count(), 9);
//! assert_eq!(points, gaussian_mixture(&mixture)?);
//! # Ok::<(), campion_clustering::generators::GeneratorError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::Range;

use campion_random::SplitMix64;

use crate::dissimilarity::Dissimilarity;
use crate::points::{Coordinate, Points, PointsError};
use crate::random::{index_below, unit_f64};

/// The parameters of [`gaussian_mixture`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussianMixture {
    /// The number of points.
    pub points: usize,
    /// The number of coordinates per point.
    pub dimension: usize,
    /// The number of clusters, at least one.
    pub clusters: usize,
    /// The bound on each centre coordinate's magnitude, finite and not negative.
    pub centre_range: f64,
    /// The standard deviation of each coordinate around its centre, finite and not
    /// negative.
    pub deviation: f64,
    /// The seed of the random draws.
    pub seed: u64,
}

/// Generates points around random centres.
///
/// It first draws each centre's coordinates uniformly from
/// [−`centre_range`, `centre_range`), centre by centre. Point i then belongs to centre
/// i mod `clusters`, so every centre has points when there are enough, and each of its
/// coordinates is the centre's plus `deviation` times a normal deviate.
pub fn gaussian_mixture<T: Coordinate>(mixture: &GaussianMixture) -> Result<Points<T>, GeneratorError> {
    noisy_gaussian_mixture(mixture, 0)
}

/// Generates the points of [`gaussian_mixture`] followed by `noise` points whose
/// coordinates are drawn uniformly from [−`centre_range`, `centre_range`), the box of the
/// centres, continuing the same random draws. With no noise, the points are those of
/// [`gaussian_mixture`].
pub fn noisy_gaussian_mixture<T: Coordinate>(
    mixture: &GaussianMixture,
    noise: usize,
) -> Result<Points<T>, GeneratorError> {
    if mixture.clusters == 0 {
        return Err(GeneratorError::InvalidParameter { parameter: "clusters" });
    }
    if !is_finite_and_not_negative(mixture.centre_range) {
        return Err(GeneratorError::InvalidParameter {
            parameter: "centre_range",
        });
    }
    if !is_finite_and_not_negative(mixture.deviation) {
        return Err(GeneratorError::InvalidParameter { parameter: "deviation" });
    }
    let mut random = SplitMix64::new(mixture.seed);
    let dimension = mixture.dimension;
    let centres: Vec<f64> = (0..mixture.clusters * dimension)
        .map(|_| symmetric_draw(&mut random, mixture.centre_range))
        .collect();
    let points = mixture.points + noise;
    let mut coordinates = Vec::with_capacity(points * dimension);
    for point in 0..mixture.points {
        let centre = point % mixture.clusters;
        for &mean in &centres[centre * dimension..(centre + 1) * dimension] {
            coordinates.push(T::from_f64(mean + mixture.deviation * normal_deviate(&mut random)));
        }
    }
    for _ in 0..noise * dimension {
        coordinates.push(T::from_f64(symmetric_draw(&mut random, mixture.centre_range)));
    }
    Ok(Points::new(coordinates, points, dimension)?)
}

/// Generates points whose coordinates are drawn uniformly from `bounds`, which must be
/// finite with its start no greater than its end, point by point.
pub fn uniform_points<T: Coordinate>(
    points: usize,
    dimension: usize,
    bounds: Range<f64>,
    seed: u64,
) -> Result<Points<T>, GeneratorError> {
    let is_valid = bounds.start.is_finite() && bounds.end.is_finite() && bounds.start <= bounds.end;
    if !is_valid {
        return Err(GeneratorError::InvalidParameter { parameter: "bounds" });
    }
    let mut random = SplitMix64::new(seed);
    let width = bounds.end - bounds.start;
    let coordinates = (0..points * dimension)
        .map(|_| T::from_f64(bounds.start + unit_f64(&mut random) * width))
        .collect();
    Ok(Points::new(coordinates, points, dimension)?)
}

/// The parameters of [`line_clusters`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineClusters {
    /// The number of points.
    pub points: usize,
    /// The number of clusters, at least one.
    pub clusters: usize,
    /// The distance between neighbouring cluster centres.
    pub spacing: u32,
    /// The largest distance of a point from its centre.
    pub spread: u32,
    /// The finite amount added to every point, which translates the data.
    pub offset: f64,
    /// The seed of the random draws.
    pub seed: u64,
}

/// Generates one-dimensional points in clusters on an integer grid, shifted by
/// `offset`.
///
/// Centre j is at j × `spacing`. Point i belongs to centre i mod `clusters` and lies at
/// a uniformly drawn integer distance of at most `spread` from it, so small spreads give
/// repeated values, and a large offset gives large values that lie close together.
pub fn line_clusters<T: Coordinate>(line: &LineClusters) -> Result<Points<T>, GeneratorError> {
    if line.clusters == 0 {
        return Err(GeneratorError::InvalidParameter { parameter: "clusters" });
    }
    if !line.offset.is_finite() {
        return Err(GeneratorError::InvalidParameter { parameter: "offset" });
    }
    let mut random = SplitMix64::new(line.seed);
    let choices = 2 * line.spread as usize + 1;
    let coordinates = (0..line.points)
        .map(|point| {
            let centre = (point % line.clusters) as f64 * f64::from(line.spacing);
            let distance = index_below(&mut random, choices) as f64 - f64::from(line.spread);
            T::from_f64(line.offset + centre + distance)
        })
        .collect();
    Ok(Points::new(coordinates, line.points, 1)?)
}

/// Generates a matrix of `objects` objects whose entries above the diagonal are drawn
/// uniformly from 0 to `max_dissimilarity` inclusive, row by row. It need not be a metric,
/// and is not declared one.
///
/// `objects` must be at least one, and `max_dissimilarity` at least zero and below
/// `i64::MAX`, which is [`Cost::INFINITY`](campion_core::Cost::INFINITY).
pub fn random_dissimilarity(
    objects: usize,
    max_dissimilarity: i64,
    seed: u64,
) -> Result<Dissimilarity<i64>, GeneratorError> {
    if objects == 0 {
        return Err(GeneratorError::InvalidParameter { parameter: "objects" });
    }
    if !(0..i64::MAX).contains(&max_dissimilarity) {
        return Err(GeneratorError::InvalidParameter {
            parameter: "max_dissimilarity",
        });
    }
    let mut random = SplitMix64::new(seed);
    let choices = max_dissimilarity as u64 + 1;
    let upper_triangle = (0..objects * (objects - 1) / 2)
        // Below `choices`, which is at most `i64::MAX`.
        .map(|_| random.below(choices) as i64)
        .collect();
    Ok(Dissimilarity::from_upper_triangle(objects, upper_triangle))
}

/// Returns a value drawn uniformly from [−`range`, `range`).
fn symmetric_draw(random: &mut SplitMix64, range: f64) -> f64 {
    (2.0 * unit_f64(random) - 1.0) * range
}

fn is_finite_and_not_negative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

/// Returns an Irwin-Hall deviate, the sum of twelve uniform draws minus six, which has
/// mean zero and variance one.
fn normal_deviate(random: &mut SplitMix64) -> f64 {
    (0..12).map(|_| unit_f64(random)).sum::<f64>() - 6.0
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// The named parameter is out of its documented range.
    InvalidParameter { parameter: &'static str },
    /// The points are not a valid point set: there are none, they have no dimensions,
    /// or a coordinate overflowed the coordinate type.
    Points(PointsError),
}

impl From<PointsError> for GeneratorError {
    fn from(error: PointsError) -> Self {
        Self::Points(error)
    }
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameter { parameter } => write!(formatter, "the parameter {parameter} is out of range"),
            Self::Points(error) => error.fmt(formatter),
        }
    }
}

impl Error for GeneratorError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidParameter { .. } => None,
            Self::Points(error) => Some(error),
        }
    }
}
