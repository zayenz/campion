//! Dissimilarity matrices: symmetric n × n matrices of costs with a zero diagonal, over
//! objects that need not be points.
//!
//! A [`Dissimilarity`] stores its strict upper triangle and is generic over [`Cost`],
//! with `i64` the exact, primary choice and `f64` the other. It comes from a caller's
//! square matrix, from points with a [`Distance`], or, with the `formats` feature, from an
//! OR-Library p-median file.
//!
//! Each matrix records whether it is known to be a metric, that is whether the triangle
//! inequality holds. Unrounded Euclidean distances and shortest-path distances are;
//! squared Euclidean distances, Euclidean distances rounded to integers and a caller's
//! matrix are not, unless the caller declares the matrix metric. Rounding can break the
//! triangle inequality:
//!
//! ```
//! use campion_clustering::{Dissimilarity, Distance, Points};
//!
//! let points = Points::new(vec![0.0, 1.4, 2.8], 3, 1)?;
//! let euclidean = Dissimilarity::from_points(points.view(), Distance::Euclidean)?;
//! assert!(euclidean.is_metric());
//!
//! // 1 + 1 < 3, so the rounded distances are not a metric.
//! let rounded = Dissimilarity::from_points_rounded(points.view(), Distance::Euclidean)?;
//! assert_eq!([rounded.dissimilarity(0, 1), rounded.dissimilarity(1, 2)], [1, 1]);
//! assert_eq!(rounded.dissimilarity(2, 0), 3);
//! assert!(!rounded.is_metric());
//!
//! let caller = Dissimilarity::from_square(&[0_i64, 2, 2, 0], 2)?;
//! assert!(!caller.is_metric());
//! assert!(caller.declare_metric().is_metric());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! An `f64` matrix also records whether its entries are known to be squared Euclidean
//! distances between points, which Ward linkage needs. A matrix built from points with
//! [`Distance::SquaredEuclidean`] is; any other matrix is not, unless the caller declares
//! it so:
//!
//! ```
//! use campion_clustering::{Dissimilarity, Distance, Points};
//!
//! let points = Points::new(vec![0.0, 2.0], 2, 1)?;
//! let squared = Dissimilarity::from_points(points.view(), Distance::SquaredEuclidean)?;
//! assert!(squared.is_squared_euclidean());
//!
//! let caller = Dissimilarity::from_square(&[0.0, 4.0, 4.0, 0.0], 2)?;
//! assert!(!caller.is_squared_euclidean());
//! assert!(caller.declare_squared_euclidean().is_squared_euclidean());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! With the `parallel` feature, building from points runs on rayon's current thread pool,
//! a row of the triangle at a time. Each entry depends on its pair of points only, so the
//! result is bit for bit that of the serial build.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;

use crate::kmeans::kernel::map_chunks;
use crate::points::{Coordinate, PointsView};

/// A symmetric matrix of dissimilarities between objects, with a zero diagonal and no
/// negative, NaN or infinite entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Dissimilarity<C> {
    objects: usize,
    /// The entries above the diagonal, row by row: (0, 1) to (0, n − 1), then (1, 2) and
    /// so on, n(n − 1)/2 in all.
    upper_triangle: Vec<C>,
    is_metric: bool,
    is_squared_euclidean: bool,
}

/// The distance between points that a matrix built from them holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Distance {
    /// The Euclidean distance, which is a metric.
    Euclidean,
    /// The square of the Euclidean distance, which is not a metric.
    SquaredEuclidean,
}

impl<C: Cost + Copy> Dissimilarity<C> {
    /// Takes `entries`, an `objects` × `objects` matrix in row-major order, which is not
    /// declared metric.
    ///
    /// Returns the first problem it finds, in this order: no objects, a length other than
    /// `objects` squared, and then, in row-major order, the first entry that is NaN or
    /// infinite, lies on the diagonal and is not zero, is negative, or lies below the
    /// diagonal and differs from its mirror above it.
    pub fn from_square(entries: &[C], objects: usize) -> Result<Self, DissimilarityError> {
        if objects == 0 {
            return Err(DissimilarityError::NoObjects);
        }
        let expected = objects.checked_mul(objects);
        if expected != Some(entries.len()) {
            return Err(DissimilarityError::LengthMismatch {
                expected,
                actual: entries.len(),
            });
        }
        let entry = |row: usize, column: usize| entries[row * objects + column];
        for row in 0..objects {
            for column in 0..objects {
                let value = entry(row, column);
                if !value.is_valid() || value.is_infinite() {
                    return Err(DissimilarityError::NotFinite { row, column });
                }
                if row == column && value != C::ZERO {
                    return Err(DissimilarityError::NonZeroDiagonal { object: row });
                }
                if value < C::ZERO {
                    return Err(DissimilarityError::Negative { row, column });
                }
                if row > column && value != entry(column, row) {
                    return Err(DissimilarityError::Asymmetric { row, column });
                }
            }
        }
        let upper_triangle = (0..objects)
            .flat_map(|row| (row + 1..objects).map(move |column| (row, column)))
            .map(|(row, column)| entry(row, column))
            .collect();
        Ok(Self::from_upper_triangle(objects, upper_triangle))
    }

    /// Takes the entries above the diagonal, row by row, which must be n(n − 1)/2 valid
    /// dissimilarities for n = `objects` of at least one. The matrix is declared neither
    /// metric nor squared Euclidean.
    pub(crate) fn from_upper_triangle(objects: usize, upper_triangle: Vec<C>) -> Self {
        debug_assert!(objects > 0 && upper_triangle.len() == objects * (objects - 1) / 2);
        Self {
            objects,
            upper_triangle,
            is_metric: false,
            is_squared_euclidean: false,
        }
    }

    /// Returns the entries above the diagonal, row by row, n(n − 1)/2 in all. The entry
    /// of two different objects is at their [`triangle_position`].
    pub(crate) fn upper_triangle(&self) -> &[C] {
        &self.upper_triangle
    }

    /// Returns the number of objects, n, which is at least one.
    pub fn object_count(&self) -> usize {
        self.objects
    }

    /// Returns the dissimilarity between objects `first` and `second`, in either order,
    /// which is zero when they are the same object.
    ///
    /// # Panics
    ///
    /// Panics if either object is not below [`object_count`](Self::object_count).
    pub fn dissimilarity(&self, first: usize, second: usize) -> C {
        assert!(
            first < self.objects && second < self.objects,
            "objects {first} and {second} are not both below {}",
            self.objects
        );
        if first == second {
            return C::ZERO;
        }
        self.upper_triangle[triangle_position(first, second, self.objects)]
    }

    /// Returns whether the matrix is known to satisfy the triangle inequality, as the
    /// [module documentation](self) describes.
    pub fn is_metric(&self) -> bool {
        self.is_metric
    }

    /// Declares that the matrix satisfies the triangle inequality, which is not checked.
    /// Algorithms whose guarantees need a metric then rely on it.
    #[must_use]
    pub fn declare_metric(self) -> Self {
        Self {
            is_metric: true,
            ..self
        }
    }
}

impl Dissimilarity<f64> {
    /// Builds the matrix of `distance` between `points`, which is metric for
    /// [`Distance::Euclidean`] and squared Euclidean for [`Distance::SquaredEuclidean`].
    ///
    /// Each entry sums the squared differences of the two points' coordinates in `f64`,
    /// axis by axis, and the Euclidean distance takes the square root of the sum.
    ///
    /// # Errors
    ///
    /// [`DissimilarityError::TooLarge`] if the triangle cannot be allocated, and
    /// [`DissimilarityError::DistanceOutOfRange`] for the first pair, in row-major order,
    /// whose distance overflows `f64`.
    pub fn from_points<T: Coordinate>(
        points: PointsView<'_, T>,
        distance: Distance,
    ) -> Result<Self, DissimilarityError> {
        let matrix = Self::build_from_points(points, distance, |value| value.is_finite().then_some(value))?;
        Ok(match distance {
            Distance::Euclidean => matrix.declare_metric(),
            Distance::SquaredEuclidean => matrix.declare_squared_euclidean(),
        })
    }

    /// Returns whether the entries are known to be squared Euclidean distances between
    /// points, as the [module documentation](self) describes.
    pub fn is_squared_euclidean(&self) -> bool {
        self.is_squared_euclidean
    }

    /// Declares that the entries are squared Euclidean distances between points, which
    /// is not checked. Ward linkage then relies on it.
    #[must_use]
    pub fn declare_squared_euclidean(self) -> Self {
        Self {
            is_squared_euclidean: true,
            ..self
        }
    }
}

impl Dissimilarity<i64> {
    /// Builds the matrix of `distance` between `points`, as
    /// [`from_points`](Dissimilarity::from_points) computes it, with each entry rounded to
    /// the nearest integer, halves away from zero. Rounding can break the triangle
    /// inequality, so the matrix is never declared metric.
    ///
    /// # Errors
    ///
    /// [`DissimilarityError::TooLarge`] if the triangle cannot be allocated, and
    /// [`DissimilarityError::DistanceOutOfRange`] for the first pair, in row-major order,
    /// whose rounded distance is not below `i64::MAX`, which is [`Cost::INFINITY`].
    pub fn from_points_rounded<T: Coordinate>(
        points: PointsView<'_, T>,
        distance: Distance,
    ) -> Result<Self, DissimilarityError> {
        // 2^63, the first `f64` above every finite `i64` cost.
        const INFINITY_AS_F64: f64 = 9_223_372_036_854_775_808.0;
        Self::build_from_points(points, distance, |value| {
            let rounded = value.round();
            // The conversion is exact: `rounded` is a whole number in [0, 2^63).
            (rounded < INFINITY_AS_F64).then_some(rounded as i64)
        })
    }
}

impl<C: Cost + Copy + Send> Dissimilarity<C> {
    /// Builds the matrix of `distance` between `points`, converting each `f64` distance
    /// with `convert`, which returns `None` for a distance out of range. The matrix is not
    /// declared metric.
    ///
    /// The rows of the triangle are the chunks of [`map_chunks`], so a parallel build fills
    /// them on several threads with the same results, and reports the first pair out of
    /// range in row-major order as a serial build does.
    fn build_from_points<T: Coordinate>(
        points: PointsView<'_, T>,
        distance: Distance,
        convert: impl Fn(f64) -> Option<C> + Sync,
    ) -> Result<Self, DissimilarityError> {
        let objects = points.point_count();
        let mut upper_triangle = zeroed_triangle(objects).ok_or(DissimilarityError::TooLarge { objects })?;
        let fill_row = |(row, entries): (usize, &mut [C])| {
            let first = points.point(row);
            for (offset, entry) in entries.iter_mut().enumerate() {
                let column = row + 1 + offset;
                let value = point_distance(first, points.point(column), distance);
                *entry = convert(value).ok_or(DissimilarityError::DistanceOutOfRange {
                    first: row,
                    second: column,
                })?;
            }
            Ok(())
        };
        map_chunks(rows_mut(&mut upper_triangle, objects), fill_row, |filled| filled)?;
        Ok(Self::from_upper_triangle(objects, upper_triangle))
    }
}

/// Returns the position in the triangle of a matrix of `objects` objects of the entry of
/// two different objects, in either order.
pub(crate) fn triangle_position(first: usize, second: usize, objects: usize) -> usize {
    debug_assert!(first != second);
    let (row, column) = (first.min(second), first.max(second));
    row_start(row, objects) + column - row - 1
}

/// Returns the position in the triangle of the first entry of `row`, the one at
/// (`row`, `row` + 1). The rows before it have n − 1, n − 2, … entries, row(2n − row −
/// 1)/2 in all; one of row and 2n − row − 1 is even.
fn row_start(row: usize, objects: usize) -> usize {
    row * (2 * objects - row - 1) / 2
}

/// Returns n(n − 1)/2 zeros for n = `objects`, or `None` if they need more than
/// `isize::MAX` bytes or the allocation fails.
fn zeroed_triangle<C: Cost + Copy>(objects: usize) -> Option<Vec<C>> {
    let entries = objects.checked_mul(objects - 1)? / 2;
    let mut triangle = Vec::new();
    triangle.try_reserve_exact(entries).ok()?;
    triangle.resize(entries, C::ZERO);
    Some(triangle)
}

/// Splits `triangle` into its rows, each with its index: row i has the n − 1 − i entries
/// to the right of the diagonal.
fn rows_mut<C>(triangle: &mut [C], objects: usize) -> Vec<(usize, &mut [C])> {
    let mut rest = triangle;
    let mut rows = Vec::with_capacity(objects);
    for row in 0..objects {
        let (entries, after) = std::mem::take(&mut rest).split_at_mut(objects - 1 - row);
        rows.push((row, entries));
        rest = after;
    }
    rows
}

/// Returns the `f64` distance between two points of the same dimension.
fn point_distance<T: Coordinate>(first: &[T], second: &[T], distance: Distance) -> f64 {
    let squared = squared_euclidean(first, second);
    match distance {
        Distance::Euclidean => squared.sqrt(),
        Distance::SquaredEuclidean => squared,
    }
}

/// Returns the squared Euclidean distance between two points of the same dimension,
/// summing the squared differences of their coordinates in `f64`, axis by axis.
///
/// Every distance between points goes through this one computation, so the point-based
/// DBSCAN of [`dbscan::PlaneInstance`](crate::dbscan::PlaneInstance) rounds exactly as
/// the matrices do.
pub(crate) fn squared_euclidean<T: Coordinate>(first: &[T], second: &[T]) -> f64 {
    first
        .iter()
        .zip(second)
        .map(|(&a, &b)| {
            let difference = a.to_f64() - b.to_f64();
            difference * difference
        })
        .sum()
}

/// The reason a dissimilarity matrix could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DissimilarityError {
    /// There are no objects.
    NoObjects,
    /// There are `actual` entries rather than objects squared, which is `None` when that
    /// square overflows `usize`.
    LengthMismatch { expected: Option<usize>, actual: usize },
    /// The entry at `row`, `column` is NaN or infinite.
    NotFinite { row: usize, column: usize },
    /// The diagonal entry of `object` is not zero.
    NonZeroDiagonal { object: usize },
    /// The entry at `row`, `column` is negative.
    Negative { row: usize, column: usize },
    /// The entry at `row`, `column`, below the diagonal, differs from the one at
    /// `column`, `row`.
    Asymmetric { row: usize, column: usize },
    /// The triangle of a matrix of `objects` objects does not fit in memory.
    TooLarge { objects: usize },
    /// The distance between points `first` and `second` is out of the range of the cost
    /// type.
    DistanceOutOfRange { first: usize, second: usize },
}

impl Display for DissimilarityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoObjects => write!(formatter, "there are no objects"),
            Self::LengthMismatch {
                expected: Some(expected),
                actual,
            } => write!(formatter, "there are {actual} entries rather than {expected}"),
            Self::LengthMismatch { expected: None, actual } => write!(
                formatter,
                "there are {actual} entries, and the square of the objects overflows"
            ),
            Self::NotFinite { row, column } => {
                write!(formatter, "the entry at row {row}, column {column} is not finite")
            }
            Self::NonZeroDiagonal { object } => {
                write!(formatter, "the diagonal entry of object {object} is not zero")
            }
            Self::Negative { row, column } => {
                write!(formatter, "the entry at row {row}, column {column} is negative")
            }
            Self::Asymmetric { row, column } => write!(
                formatter,
                "the entry at row {row}, column {column} differs from the one at row {column}, column {row}"
            ),
            Self::TooLarge { objects } => {
                write!(formatter, "a matrix of {objects} objects does not fit in memory")
            }
            Self::DistanceOutOfRange { first, second } => write!(
                formatter,
                "the distance between points {first} and {second} is out of range"
            ),
        }
    }
}

impl Error for DissimilarityError {}
