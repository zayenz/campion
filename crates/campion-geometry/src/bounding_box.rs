//! Axis-aligned bounding boxes.

use crate::coordinate::Coordinate;
use crate::point::Point;

/// A closed axis-aligned box, which may be a segment or a single point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox<T> {
    min: Point<T>,
    max: Point<T>,
}

impl<T: Coordinate> BoundingBox<T> {
    /// Returns the smallest box that holds both `corner` and `opposite`, which
    /// can be any two opposite corners.
    pub fn new(corner: Point<T>, opposite: Point<T>) -> Self {
        let (min_x, max_x) = ordered(corner.x(), opposite.x());
        let (min_y, max_y) = ordered(corner.y(), opposite.y());
        Self {
            min: Point::from_validated(min_x, min_y),
            max: Point::from_validated(max_x, max_y),
        }
    }

    /// Returns the corner with the least coordinates.
    pub fn min(&self) -> Point<T> {
        self.min
    }

    /// Returns the corner with the greatest coordinates.
    pub fn max(&self) -> Point<T> {
        self.max
    }

    /// Returns the smallest box that holds both this box and `other`.
    pub fn union(&self, other: &Self) -> Self {
        let lesser = |a: T, b: T| ordered(a, b).0;
        let greater = |a: T, b: T| ordered(a, b).1;
        Self {
            min: Point::from_validated(lesser(self.min.x(), other.min.x()), lesser(self.min.y(), other.min.y())),
            max: Point::from_validated(
                greater(self.max.x(), other.max.x()),
                greater(self.max.y(), other.max.y()),
            ),
        }
    }

    /// Returns whether this box and `other` share a point, including a point
    /// on their boundaries.
    pub fn intersects(&self, other: &Self) -> bool {
        self.min.x() <= other.max.x()
            && other.min.x() <= self.max.x()
            && self.min.y() <= other.max.y()
            && other.min.y() <= self.max.y()
    }

    /// Returns whether every point of `other` lies in this box.
    pub fn contains(&self, other: &Self) -> bool {
        self.contains_point(other.min) && self.contains_point(other.max)
    }

    /// Returns whether `point` lies in this box or on its boundary.
    pub fn contains_point(&self, point: Point<T>) -> bool {
        (self.min.x()..=self.max.x()).contains(&point.x()) && (self.min.y()..=self.max.y()).contains(&point.y())
    }

    /// Returns the exact squared Euclidean distance from `point` to the
    /// nearest point of this box, which is zero inside it.
    pub fn squared_distance(&self, point: Point<T>) -> T::Squared {
        point.squared_distance(self.nearest_point(point))
    }

    /// Returns the point of this box nearest to `point`.
    fn nearest_point(&self, point: Point<T>) -> Point<T> {
        let clamp = |value: T, min: T, max: T| {
            if value < min {
                min
            } else if value > max {
                max
            } else {
                value
            }
        };
        Point::from_validated(
            clamp(point.x(), self.min.x(), self.max.x()),
            clamp(point.y(), self.min.y(), self.max.y()),
        )
    }
}

/// Returns `a` and `b`, the lesser first.
fn ordered<T: Coordinate>(a: T, b: T) -> (T, T) {
    if b < a { (b, a) } else { (a, b) }
}
