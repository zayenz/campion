//! Points and the orientation of three of them.

use std::cmp::Ordering;

use crate::coordinate::{Coordinate, CoordinateError};

/// A point whose coordinates the predicates answer exactly.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point<T> {
    x: T,
    y: T,
}

impl<T: Coordinate> Point<T> {
    /// Returns the point at (`x`, `y`), or the first coordinate's problem: NaN
    /// or infinite, or outside the range of [`Coordinate::validate`].
    pub fn new(x: T, y: T) -> Result<Self, CoordinateError> {
        Ok(Self {
            x: x.validate()?,
            y: y.validate()?,
        })
    }

    /// Returns the point at (`x`, `y`), whose coordinates the caller took
    /// from points, so they are already validated.
    pub(crate) fn from_validated(x: T, y: T) -> Self {
        Self { x, y }
    }

    /// Returns the x coordinate.
    pub fn x(self) -> T {
        self.x
    }

    /// Returns the y coordinate.
    pub fn y(self) -> T {
        self.y
    }

    /// Returns the exact squared Euclidean distance to `other`.
    pub fn squared_distance(self, other: Self) -> T::Squared {
        T::squared_distance(self, other)
    }
}

/// The side of a directed line on which a point lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Orientation {
    /// To the right: the three points turn clockwise.
    Clockwise,
    /// On the line, or the line's two points coincide.
    Collinear,
    /// To the left: the three points turn counterclockwise.
    CounterClockwise,
}

impl Orientation {
    /// Returns the orientation whose determinant has the sign `sign`.
    pub(crate) fn from_sign(sign: Ordering) -> Self {
        match sign {
            Ordering::Less => Self::Clockwise,
            Ordering::Equal => Self::Collinear,
            Ordering::Greater => Self::CounterClockwise,
        }
    }
}

/// Returns the exact orientation of `c` relative to the line from `a` to `b`,
/// with the y axis pointing up.
///
/// ```
/// use campion_geometry::{Orientation, Point, orientation};
///
/// let a = Point::new(0, 0)?;
/// let b = Point::new(2, 0)?;
/// assert_eq!(orientation(a, b, Point::new(1, 1)?), Orientation::CounterClockwise);
/// assert_eq!(orientation(a, b, Point::new(5, 0)?), Orientation::Collinear);
/// # Ok::<(), campion_geometry::CoordinateError>(())
/// ```
pub fn orientation<T: Coordinate>(a: Point<T>, b: Point<T>, c: Point<T>) -> Orientation {
    T::orientation(a, b, c)
}
