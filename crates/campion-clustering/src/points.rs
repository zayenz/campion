//! Point sets: n points in d dimensions, stored row-major, with `f32` or `f64`
//! coordinates.
//!
//! [`Points`] owns its coordinates and [`PointsView`] borrows them, for example from a
//! NumPy buffer. Both are validated when built, and every solver reads points through a
//! [`PointsView`], so owned and borrowed input take the same path:
//!
//! ```
//! use campion_clustering::{Points, PointsError, PointsView};
//!
//! let coordinates = [0.0_f32, 1.0, 2.0, 3.0, 4.0, 5.0];
//! let view = PointsView::new(&coordinates, 3, 2)?;
//! assert_eq!(view.point(1), &[2.0, 3.0]);
//!
//! let points = Points::new(coordinates.to_vec(), 3, 2)?;
//! assert_eq!(points.view(), view);
//! assert_eq!(
//!     PointsView::new(&[0.0, f64::NAN], 1, 2),
//!     Err(PointsError::NonFiniteCoordinate { point: 0, axis: 1 })
//! );
//! # Ok::<(), PointsError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::ops::{Add, Mul, Sub};

mod sealed {
    pub trait Sealed {}
    impl Sealed for f32 {}
    impl Sealed for f64 {}
}

/// A coordinate type, which is `f32` or `f64`.
///
/// Coordinates, centroids and distances use this type. Cluster sums and every reported
/// cost use `f64`, so that an `f32` run keeps its precision where rounding adds up.
pub trait Coordinate:
    sealed::Sealed + Copy + Send + Sync + PartialOrd + Debug + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
    /// Zero, where a sum of distance terms starts.
    const ZERO: Self;

    /// The difference between 1 and the next larger coordinate, which bounds the
    /// relative rounding error of one operation.
    const EPSILON: Self;

    /// The smallest positive normal coordinate, below which rounding error is absolute
    /// rather than relative.
    const MIN_POSITIVE: Self;

    /// Converts this coordinate to `f64`, which is exact.
    fn to_f64(self) -> f64;

    /// Converts `value` to the nearest coordinate, which may be infinite for `f32`.
    fn from_f64(value: f64) -> Self;

    /// Returns whether this coordinate is neither NaN nor infinite.
    fn is_finite(self) -> bool;

    /// Returns the least coordinate greater than this one, one unit in the last place
    /// up.
    fn next_up(self) -> Self;
}

impl Coordinate for f32 {
    const ZERO: Self = 0.0;
    const EPSILON: Self = f32::EPSILON;
    const MIN_POSITIVE: Self = f32::MIN_POSITIVE;

    fn to_f64(self) -> f64 {
        f64::from(self)
    }

    fn from_f64(value: f64) -> Self {
        value as f32
    }

    fn is_finite(self) -> bool {
        f32::is_finite(self)
    }

    fn next_up(self) -> Self {
        f32::next_up(self)
    }
}

impl Coordinate for f64 {
    const ZERO: Self = 0.0;
    const EPSILON: Self = f64::EPSILON;
    const MIN_POSITIVE: Self = f64::MIN_POSITIVE;

    fn to_f64(self) -> f64 {
        self
    }

    fn from_f64(value: f64) -> Self {
        value
    }

    fn is_finite(self) -> bool {
        f64::is_finite(self)
    }

    fn next_up(self) -> Self {
        f64::next_up(self)
    }
}

/// Validated points that borrow their row-major coordinates.
///
/// There is at least one point and one dimension, and every coordinate is finite.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointsView<'a, T> {
    coordinates: &'a [T],
    dimension: usize,
}

impl<'a, T: Coordinate> PointsView<'a, T> {
    /// Views `coordinates` as `points` points of `dimension` coordinates each, the first
    /// point's coordinates first.
    ///
    /// Returns the first problem it finds, in this order: no points, no dimensions, a
    /// length other than `points` × `dimension`, and then the first coordinate that is
    /// NaN or infinite.
    pub fn new(coordinates: &'a [T], points: usize, dimension: usize) -> Result<Self, PointsError> {
        if points == 0 {
            return Err(PointsError::NoPoints);
        }
        if dimension == 0 {
            return Err(PointsError::NoDimensions);
        }
        let expected = points.checked_mul(dimension);
        if expected != Some(coordinates.len()) {
            return Err(PointsError::LengthMismatch {
                expected,
                actual: coordinates.len(),
            });
        }
        if let Some(index) = coordinates.iter().position(|coordinate| !coordinate.is_finite()) {
            return Err(PointsError::NonFiniteCoordinate {
                point: index / dimension,
                axis: index % dimension,
            });
        }
        Ok(Self { coordinates, dimension })
    }

    /// Returns the number of points, which is at least one.
    pub fn point_count(&self) -> usize {
        self.coordinates.len() / self.dimension
    }

    /// Returns the number of coordinates per point, which is at least one.
    pub fn dimension(&self) -> usize {
        self.dimension
    }

    /// Returns the coordinates of point `index`.
    ///
    /// # Panics
    ///
    /// Panics if `index` is not below [`point_count`](Self::point_count).
    pub fn point(&self, index: usize) -> &'a [T] {
        &self.coordinates[index * self.dimension..(index + 1) * self.dimension]
    }

    /// Returns all coordinates, row-major.
    pub fn coordinates(&self) -> &'a [T] {
        self.coordinates
    }
}

/// Validated points that own their row-major coordinates, with the guarantees of
/// [`PointsView`].
#[derive(Debug, Clone, PartialEq)]
pub struct Points<T> {
    coordinates: Vec<T>,
    dimension: usize,
}

impl<T: Coordinate> Points<T> {
    /// Takes `coordinates` as `points` points of `dimension` coordinates each, with the
    /// checks of [`PointsView::new`].
    pub fn new(coordinates: Vec<T>, points: usize, dimension: usize) -> Result<Self, PointsError> {
        PointsView::new(&coordinates, points, dimension)?;
        Ok(Self { coordinates, dimension })
    }

    /// Returns a view of these points, which the solvers take.
    pub fn view(&self) -> PointsView<'_, T> {
        PointsView {
            coordinates: &self.coordinates,
            dimension: self.dimension,
        }
    }
}

/// The reason coordinates are not a valid point set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointsError {
    /// There are no points.
    NoPoints,
    /// The points have no coordinates.
    NoDimensions,
    /// There are `actual` coordinates rather than points × dimension, which is `None`
    /// when that product overflows `usize`.
    LengthMismatch { expected: Option<usize>, actual: usize },
    /// The coordinate of `point` on `axis` is NaN or infinite.
    NonFiniteCoordinate { point: usize, axis: usize },
}

impl Display for PointsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPoints => write!(formatter, "there are no points"),
            Self::NoDimensions => write!(formatter, "the points have no dimensions"),
            Self::LengthMismatch {
                expected: Some(expected),
                actual,
            } => write!(formatter, "there are {actual} coordinates rather than {expected}"),
            Self::LengthMismatch { expected: None, actual } => write!(
                formatter,
                "there are {actual} coordinates, and points times dimension overflows"
            ),
            Self::NonFiniteCoordinate { point, axis } => {
                write!(
                    formatter,
                    "point {point} has a coordinate on axis {axis} that is not finite"
                )
            }
        }
    }
}

impl Error for PointsError {}
