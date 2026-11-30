# Geometry

`campion-geometry` is a foundation crate with 2-D points, axis-aligned boxes
and line segments over `i64` or `f64` coordinates. Families use it as a
building block; it has no solvers, runner adapter or registry entries.

## Exactness

Every predicate gives the answer that exact rational arithmetic gives on the
coordinates as stored:

- `orientation(a, b, c)`: whether `c` lies to the left of, to the right of or
  on the line from `a` to `b`.
- `LineSegment::intersects`: whether two closed segments share a point.
  Touching at an end point counts, collinear segments intersect when they
  overlap or touch, and a zero-length segment intersects the segments it lies
  on.
- `BoundingBox::intersects`, `contains` and `contains_point`, on closed boxes.
- `BoundingBox::squared_distance` and `Point::squared_distance`: the squared
  Euclidean distance, as `u128` for `i64` and as `SquaredF64` for `f64`,
  which compares exactly.

Exactness covers the stored values. A decimal literal such as `0.1` is rounded
when it becomes an `f64`, and the predicates answer for the rounded value.

## Accepted coordinates

The constructors accept exactly the coordinates for which these guarantees
hold, and reject the rest with a `CoordinateError`:

| Type | Accepted | Why |
|---|---|---|
| `i64` | magnitude at most 2^62 − 1 | Differences stay below 2^63 and products of two below 2^126, so every determinant and squared distance fits in `i128`. |
| `f64` | finite, and zero or of magnitude from 2^−480 to 2^480 | Products stay below 2^962, and every accepted value is a multiple of 2^−532, so every product's rounding error is a multiple of 2^−1064 and representable. Neither overflow nor underflow can occur. |

## How it is computed

`i64` predicates widen to `i128`, where the bound rules out overflow.

`f64` predicates follow Shewchuk, "Adaptive Precision Floating-Point
Arithmetic and Fast Robust Geometric Predicates" (1997). Orientation first
evaluates the determinant in plain `f64` and accepts its sign when it exceeds
Shewchuk's error bound, which it does except for nearly collinear points.
Otherwise it sums the six products of the expanded determinant exactly as a
floating-point expansion: each product is split into its rounded value and its
exact error with a fused multiply-add, and the parts are accumulated without
rounding. Squared distances are always kept as such an expansion, and two of
them compare through the sign of their exact difference. Nothing allocates.

Segment intersection and box predicates only combine orientations and
coordinate comparisons, so they inherit exactness.

The `robust` crate, a port of Shewchuk's predicates, was not used: it does not
bound the input, so its answers can be wrong under underflow, and it has no
exact squared distances.

## Testing

Property tests compare every predicate with an exact-rational oracle on
generated `i64` and `f64` inputs: small grids full of collinear, touching and
zero-length cases, coordinates up to the `i64` bound, `f64` values of every
accepted magnitude, and points a few units in the last place off a line.
