//! The coordinate types, their accepted ranges and their exact arithmetic.

use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};
use std::ops::{Add, Sub};

use crate::float::{self, SquaredF64};
use crate::point::{Orientation, Point};

mod sealed {
    pub trait Sealed {}
    impl Sealed for i64 {}
    impl Sealed for f64 {}
}

/// The largest magnitude of an `i64` coordinate, 2^62 − 1.
///
/// Coordinate differences then stay below 2^63 and products of two of them
/// below 2^126, so an orientation determinant or a squared distance fits in
/// `i128`.
pub const MAX_I64_COORDINATE: i64 = (1 << 62) - 1;

/// The largest magnitude of an `f64` coordinate, 2^480.
///
/// Products of two coordinate differences then stay below 2^962, far from
/// overflow.
pub const MAX_F64_MAGNITUDE: f64 = f64::from_bits((1023 + 480) << 52);

/// The smallest magnitude of a nonzero `f64` coordinate, 2^−480.
///
/// Every accepted coordinate is then a multiple of 2^−532, so every product
/// the predicates form is a multiple of 2^−1064 and its rounding error is
/// itself an `f64`, never lost to underflow.
pub const MIN_F64_MAGNITUDE: f64 = f64::from_bits((1023 - 480) << 52);

/// A coordinate type, which is `i64` or `f64`.
///
/// Its methods are the exact arithmetic behind the predicates of
/// [`Point`](crate::Point), [`BoundingBox`](crate::BoundingBox) and
/// [`LineSegment`](crate::LineSegment), which callers normally use instead.
///
/// Sums and differences of two accepted coordinates are exact for `i64` and
/// rounded for `f64`; the predicates never rely on them, and the
/// [`RTree`](crate::RTree) uses them only to order its items.
pub trait Coordinate:
    sealed::Sealed + Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Debug + Send + Sync
{
    /// An exact squared distance between two points of this type, which is
    /// `u128` for `i64` and [`SquaredF64`] for `f64`.
    type Squared: Copy + Ord + Debug;

    /// The coordinate zero.
    const ZERO: Self;

    /// Returns this coordinate if the predicates answer it exactly: see
    /// [`MAX_I64_COORDINATE`], [`MIN_F64_MAGNITUDE`] and [`MAX_F64_MAGNITUDE`].
    fn validate(self) -> Result<Self, CoordinateError>;

    /// Returns the orientation of `c` relative to the line from `a` to `b`.
    fn orientation(a: Point<Self>, b: Point<Self>, c: Point<Self>) -> Orientation;

    /// Returns the squared Euclidean distance between `a` and `b`.
    fn squared_distance(a: Point<Self>, b: Point<Self>) -> Self::Squared;

    /// Returns the square of this accepted coordinate.
    fn square(self) -> Self::Squared;
}

impl Coordinate for i64 {
    type Squared = u128;

    const ZERO: Self = 0;

    fn validate(self) -> Result<Self, CoordinateError> {
        if (-MAX_I64_COORDINATE..=MAX_I64_COORDINATE).contains(&self) {
            Ok(self)
        } else {
            Err(CoordinateError::OutOfRange)
        }
    }

    fn orientation(a: Point<Self>, b: Point<Self>, c: Point<Self>) -> Orientation {
        let difference = |to: i64, from: i64| i128::from(to) - i128::from(from);
        let determinant =
            difference(b.x(), a.x()) * difference(c.y(), a.y()) - difference(b.y(), a.y()) * difference(c.x(), a.x());
        Orientation::from_sign(determinant.cmp(&0))
    }

    fn squared_distance(a: Point<Self>, b: Point<Self>) -> u128 {
        let squared_gap = |to: i64, from: i64| (i128::from(to) - i128::from(from)).unsigned_abs().pow(2);
        squared_gap(b.x(), a.x()) + squared_gap(b.y(), a.y())
    }

    fn square(self) -> u128 {
        u128::from(self.unsigned_abs()).pow(2)
    }
}

impl Coordinate for f64 {
    type Squared = SquaredF64;

    const ZERO: Self = 0.0;

    fn validate(self) -> Result<Self, CoordinateError> {
        if !self.is_finite() {
            return Err(CoordinateError::NotFinite);
        }
        let magnitude = self.abs();
        if magnitude == 0.0 || (MIN_F64_MAGNITUDE..=MAX_F64_MAGNITUDE).contains(&magnitude) {
            Ok(self)
        } else {
            Err(CoordinateError::OutOfRange)
        }
    }

    fn orientation(a: Point<Self>, b: Point<Self>, c: Point<Self>) -> Orientation {
        float::orientation(a, b, c)
    }

    fn squared_distance(a: Point<Self>, b: Point<Self>) -> SquaredF64 {
        float::squared_distance(a, b)
    }

    fn square(self) -> SquaredF64 {
        float::square(self)
    }
}

/// The reason a value is not an accepted coordinate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoordinateError {
    /// The `f64` value is NaN or infinite.
    NotFinite,
    /// The value lies outside the range of its type that the predicates
    /// answer exactly.
    OutOfRange,
}

impl Display for CoordinateError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite => write!(formatter, "the coordinate is not finite"),
            Self::OutOfRange => write!(formatter, "the coordinate is outside the exactly answered range"),
        }
    }
}

impl Error for CoordinateError {}
