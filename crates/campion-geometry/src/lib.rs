//! 2-D points, axis-aligned boxes and line segments over `i64` or `f64`
//! coordinates, with exact predicates, and an R-tree over boxes.
//!
//! Every predicate gives the answer exact arithmetic would give, for both
//! coordinate types: orientation, segment intersection, box intersection and
//! containment, and the squared distance from a box to a point. Constructors
//! accept exactly the coordinates for which this holds, so a value that builds
//! is always answered exactly:
//!
//! - `i64` coordinates lie within ±[`MAX_I64_COORDINATE`], which is 2^62 − 1,
//!   so that every intermediate fits in `i128`.
//! - `f64` coordinates are finite and either zero or of a magnitude between
//!   [`MIN_F64_MAGNITUDE`] and [`MAX_F64_MAGNITUDE`], 2^−480 and 2^480, so
//!   that the exact arithmetic of the predicates never overflows or underflows.
//!
//! [`RTree`] is an immutable packed R-tree over items with bounding boxes,
//! which finds the items whose boxes intersect a query box or lie within a
//! [`Radius`] of a point, exactly and without allocating.
//!
//! `docs/geometry.md` explains how each guarantee is met.
//!
//! ```
//! use campion_geometry::{LineSegment, Orientation, Point, orientation};
//!
//! let a = Point::new(0.0, 0.0)?;
//! let b = Point::new(1.0, 3.0)?;
//! let c = Point::new(0.1, 0.3)?;
//! // As f64, 0.3 is a little less than three times 0.1, so c lies just below
//! // the line from a to b.
//! assert_eq!(orientation(a, b, c), Orientation::Clockwise);
//!
//! let steep = LineSegment::new(a, b);
//! let crossing = LineSegment::new(Point::new(0.0, 1.0)?, Point::new(1.0, 0.0)?);
//! assert!(steep.intersects(&crossing));
//! assert!(Point::new(f64::NAN, 0.0).is_err());
//! # Ok::<(), campion_geometry::CoordinateError>(())
//! ```

mod bounding_box;
mod coordinate;
mod float;
mod point;
mod rtree;
mod segment;

pub use bounding_box::BoundingBox;
pub use coordinate::{Coordinate, CoordinateError, MAX_F64_MAGNITUDE, MAX_I64_COORDINATE, MIN_F64_MAGNITUDE};
pub use float::SquaredF64;
pub use point::{Orientation, Point, orientation};
pub use rtree::{Order, RTree, Radius};
pub use segment::LineSegment;
