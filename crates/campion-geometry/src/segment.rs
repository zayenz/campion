//! Line segments and their intersection.

use crate::bounding_box::BoundingBox;
use crate::coordinate::Coordinate;
use crate::point::{Orientation, Point, orientation};

/// The closed line segment between two points, which may coincide.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSegment<T> {
    start: Point<T>,
    end: Point<T>,
}

impl<T: Coordinate> LineSegment<T> {
    /// Returns the segment from `start` to `end`; a zero-length segment, where
    /// they are equal, is the single point.
    pub fn new(start: Point<T>, end: Point<T>) -> Self {
        Self { start, end }
    }

    /// Returns the first end point.
    pub fn start(&self) -> Point<T> {
        self.start
    }

    /// Returns the second end point.
    pub fn end(&self) -> Point<T> {
        self.end
    }

    /// Returns the smallest box that holds this segment.
    pub fn bounding_box(&self) -> BoundingBox<T> {
        BoundingBox::new(self.start, self.end)
    }

    /// Returns whether this segment and `other` share a point, exactly.
    ///
    /// Segments that only touch, at an end point or where one end lies on the
    /// other segment, intersect. Collinear segments intersect when they
    /// overlap or touch, and a zero-length segment intersects the segments it
    /// lies on.
    ///
    /// ```
    /// use campion_geometry::{LineSegment, Point};
    ///
    /// let segment = |x1, y1, x2, y2| -> Result<_, campion_geometry::CoordinateError> {
    ///     Ok(LineSegment::new(Point::new(x1, y1)?, Point::new(x2, y2)?))
    /// };
    /// let base = segment(0, 0, 4, 0)?;
    /// assert!(base.intersects(&segment(4, 0, 6, 0)?)); // collinear, touching
    /// assert!(base.intersects(&segment(2, 0, 2, 0)?)); // zero-length, on the segment
    /// assert!(!base.intersects(&segment(5, 0, 6, 0)?)); // collinear, apart
    /// # Ok::<(), campion_geometry::CoordinateError>(())
    /// ```
    pub fn intersects(&self, other: &Self) -> bool {
        let other_start_side = orientation(self.start, self.end, other.start);
        let other_end_side = orientation(self.start, self.end, other.end);
        let start_side = orientation(other.start, other.end, self.start);
        let end_side = orientation(other.start, other.end, self.end);
        let all_collinear = [other_start_side, other_end_side, start_side, end_side]
            .iter()
            .all(|&side| side == Orientation::Collinear);
        if all_collinear {
            // All four end points lie on one line, where segments meet exactly
            // when their boxes do.
            return self.bounding_box().intersects(&other.bounding_box());
        }
        meets_line(other_start_side, other_end_side) && meets_line(start_side, end_side)
    }
}

/// Returns whether a segment whose end points lie on the sides `start` and
/// `end` of a line meets that line.
fn meets_line(start: Orientation, end: Orientation) -> bool {
    start == Orientation::Collinear || end == Orientation::Collinear || start != end
}
