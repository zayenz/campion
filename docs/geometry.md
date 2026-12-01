# Geometry

`campion-geometry` is a foundation crate with 2-D points, axis-aligned boxes
and line segments over `i64` or `f64` coordinates, and an R-tree over items
with bounding boxes. Families use it as a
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

## R-tree

`RTree` is an immutable packed R-tree over items of any type, with a function
that gives each item's bounding box. It ports the simplified STR index of the
half-checking propagators code (`spatial_index.h` in
[zayenz/half-checking-propagators](https://github.com/zayenz/half-checking-propagators)):

- The build splits the items in two, alternating the x and y axes, down to
  leaves of at most 8 items, then pairs adjacent leaves level by level into a
  binary tree whose nodes share one vector. Only the partition at each split
  matters, so it selects the median instead of sorting.
- `visit` and `collect` find the items whose boxes intersect a query box.
- `visit_within` finds the items whose boxes lie within Euclidean distance `r`
  of a point, boundary included. `Radius::new(r)` checks `r` once and keeps its
  exact square, which the query compares with exact squared box distances, so
  the answer is exact for both coordinate types. DBSCAN over 2-D points
  (`campion_clustering::dbscan::PlaneInstance`) uses the box query instead,
  with a square a little wider than `eps`, and decides each candidate with
  the matrix path's own `f64` distance: on its 220,000-point benchmark the
  radius query's exact squared distances made each query about seventeen
  times slower.
- Queries walk the tree recursively and allocate nothing beyond the caller's
  output; a counting-allocator test checks this.

### Ordering

The build orders the items of a range along the split axis in one of two ways:

- `Order::WidthFirst`, the original's: by box width (or height), then by
  greatest x (or y). The paper reports that it beat plain STR on the edges of
  TSP instances, because long edges cover most others.
- `Order::Centre`, plain STR: by box centre.

For points both orders sort by the coordinate, so they build the same tree.

Measured with `cargo bench -p campion-geometry` (divan, release profile,
fastest of 10 or 20 samples, on a shared and loaded machine, 2026-11-30):

| Workload | Width-first | Centre |
|---|---|---|
| 12,720 edges of 160 random integer points: build | 1.44 ms | 1.38 ms |
| the same: query the box of every edge | 1.03 s | 0.57 s |
| 100,000 uniform `f64` points: build | 16.1 ms | 15.8 ms |
| the same: 10,000 box queries of side 10 | 6.1 ms | 6.1 ms |
| the same: 10,000 radius queries, r = 5 | 80.5 ms | 80.4 ms |
| 100,000 points in 50 clusters: build | 16.2 ms | 16.0 ms |
| the same: 10,000 box queries of side 10 | 16.2 ms | 16.0 ms |
| the same: 10,000 radius queries, r = 5 | 368 ms | 368 ms |

`Order::Centre` is the default. On points the two orders are equal, as
expected, and on the original use, the edges of a Euclidean point set,
centre ordering answered the queries nearly twice as fast, against the
paper's report. A likely cause is that width-first ordering puts the many
long edges together in leaves whose boxes cover most of the plane, so most
queries enter them. Both orders here share the binary split, which may differ
from the baseline the paper measured. `Order::WidthFirst` stays so that the comparison can be
repeated.

## Testing

Property tests compare every predicate with an exact-rational oracle on
generated `i64` and `f64` inputs: small grids full of collinear, touching and
zero-length cases, coordinates up to the `i64` bound, `f64` values of every
accepted magnitude, and points a few units in the last place off a line.
Property tests compare the R-tree's box and radius queries with a brute-force
scan, for both coordinate types and both orders, on small grids dense in
duplicates and on spread-out inputs of up to 200 items, and unit tests cover
the empty tree, a single item and 100 identical items.
