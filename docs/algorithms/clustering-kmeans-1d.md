# Exact one-dimensional k-means

Maturity: preview. The module is `campion_clustering::kmeans_1d`, and its id in run
records and `algorithms.toml` is `clustering.kmeans_1d`. The facade reaches it as
`campion::clustering::kmeans_1d` with the default `clustering` feature. Python reaches it
as `campion.clustering.kmeans_1d`, and C++ as
`campion::clustering::kmeans_1d`.

## What it does

`kmeans_1d::solve` takes a `campion_clustering::kmeans::Instance` of n points in one
dimension and a number of clusters k between 1 and n, and returns a clustering of least
partition SSE, the sum of squared distances from each point to the mean of its cluster.
It reports the clustering as optimal. Clusters are numbered from the smallest values up,
and the centroids are the clusters' means. Points may be `f32` or `f64`; the arithmetic
is in `f64` either way.

Points in more than one dimension are the error `KMeans1dError::NotOneDimensional`.
Points so far apart that the segment costs would overflow are
`KMeans1dError::NumericRange`.

## The algorithm

On a line, every optimal cluster is a segment, a run of consecutive points in sorted
order, so the optimum is a split of the sorted points into k segments. After sorting,
the solver fills one row of a dynamic programme per number of segments i: for each
prefix of m points, the least cost of splitting it into i segments, the least over the
start j of the last segment of row i − 1's cost at j plus the SSE of points j to m. The
best j does not fall as m grows, so each row is searched by divide and conquer, as
Grønlund et al. describe: the middle prefix is solved over its whole range of starts,
and the halves on either side then search only the starts up to or from its best one.
Ties take the lowest start.

The SSE of a segment comes in constant time from prefix sums of the values and of their
squares. Each row takes O(n log n) time, the whole solve O(k · n log n) after the sort,
and it keeps the best start of every prefix in every row, O(k · n) memory, to read the
split back.

One node is one row of the programme after the first, so a finished solve counts k − 1
nodes. Before each such row, the solve stops once the node limit or the time limit is
reached, and then reports an unknown outcome. A zero node budget therefore gives an
unknown outcome for k ≥ 2, as an expired time limit does.

## What `Optimal` means in floating point

The raw segment cost Σx² − (Σx)²/m cancels badly for large values close together: for
`[1e12, 1e12 + 1, 1e12 + 2]` it is far from the true SSE of 2 in `f64`, and such errors
can change which split the programme prefers. Centring the data helps only for segments
near the centre, so the solver centres the sorted values on the middle one and keeps
both prefix sums in double-double arithmetic, about 106 bits, with each square formed
exactly by a fused multiply-add. A segment's cost is then within roughly 2⁻¹⁰⁴ · n · R²
of its exact SSE, where R is the largest distance from the middle value, apart from the
rounding of each centred value to `f64`.

`Optimal` therefore means: no split of the sorted points into k segments has a lower
total of these computed segment costs, so the true optimum is within that error of the
clustering returned. The reported cost is not the programme's total but the partition
SSE of the returned labels, which the checker recomputes in `f64` with its own rounding,
so the two agree exactly.

## Checking a result

`kmeans::Instance` implements `campion_core::SolutionChecker`. The checker confirms that
there is one label per point, each below k, and k centroids, and recomputes the
partition SSE from the labels and the points alone.

## The oracle

Tests compare the solver with the brute-force oracle, `clustering.brute_force`, for every
k on small generated instances: uniform points, clustered points with repeated values,
k = n, coordinates translated by 1e12, values 1e-12 apart, and two tight groups far on
either side of the middle point, where centring alone picks a worse split. Each
comparison uses the checker's SSE of both clusterings. Property tests show that
permuting the points leaves the optimal SSE unchanged and that it never rises as k grows.

## Command line

```sh
printf '9\n0\n3\n5\n' > line.points
cargo run --release -p campion-cli -- clustering kmeans line.points -k 2 --algorithm kmeans-1d
```

```text
status: Optimal
cost: 12.5
labels: 1 0 0 1
centroids: 1.5; 7
```

`campion clustering kmeans --algorithm kmeans-1d` reads the same points files as Lloyd's
algorithm, which `campion_clustering::formats` describes, one coordinate per line, and
`-k` gives the number of clusters. Lloyd's `--seed`, `--seeding` and `--max-iterations`
do not apply, and giving one exits with code 2. `--time-limit` stops the solve; a solve
stopped before it finishes exits with code 4.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
A file that cannot be read, more clusters than points and points in more than one
dimension print an error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::kmeans::Instance;
use campion_clustering::{Points, kmeans_1d};
use campion_core::{Limits, Outcome};

let points = Points::new(vec![9.0, 0.0, 10.0, 1.0, 11.0], 5, 1)?;
let report = kmeans_1d::solve(&Instance::new(points.view(), 2)?, Limits::default())?;

let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
assert_eq!(clustering.assignment().labels, [1, 0, 1, 0, 1]);
assert_eq!(clustering.cost(), 2.5);
```

## Python

```python
import gecode_iris as iris
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/line.points").array("coordinates")

result = clustering.kmeans_1d(points, 2)
print(result.labels, result.centroids.tolist(), result.cost)
```

```text
[1 0 0 1] [[1.5], [7.0]] 12.5
```

The points have shape `(n, 1)`. The points are an `(n, d)` NumPy array of `float32` or `float64`, which the solver reads
in place when it is aligned and C-contiguous. It copies other layouts. Any other dtype
raises `TypeError`.
The labels are an `int64` array, the centroids a `(k, d)` array of the points' dtype, and
the cost a `float`, all exactly as in Rust and on the command line. The solve releases the
GIL, and Python has no limits and no checker.

## C++

`campion::clustering::kmeans_1d` takes points of dimension one; others are
`ClusteringError::NotOneDimensional`:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/line.points");
auto points = clustering::Points::read(bytes).ok().value();

auto result = clustering::kmeans_1d(points->coordinates(), points->point_count(), points->dimension(), 2)
                  .ok().value();
// result->labels() holds 1 0 0 1, result->centroids() 1.5 7, and result->cost() is 12.5.
```

The coordinates are a span of `float` or `double`, point by point, with the point count
and the dimension; the solve reads them in place, and `float` points give `float`
centroids. `clustering::Points::read` reads a points file with the Iris spec, as `double`
coordinates. The result's `labels()` are `size_t` clusters, its `centroids()` k rows of d
coordinates, and its `cost()` the partition SSE as a `double`, all exactly as in Rust and
on the command line; the spans stay valid while the result lives. A refused input is an
error result rather than an exception, a `clustering::ClusteringError`, and a bug is
`Panic`. C++ has no limits and no checker.

## Benchmarks

`benchmarks/clustering-kmeans-1d.toml` holds three instances generated by
`campion_clustering::generators::line_clusters`: 10 points in 3 clusters, 1,000 points
in 8 overlapping clusters translated by 1e9, and 20,000 points in 16 overlapping
clusters translated by 1e12. Small spreads repeat values. Each entry's options give k.
The known values are regression values: the partition SSE of the DP's own runs,
written to 14 significant digits. The manifest test solves each instance again, checks
the labels with the checker, confirms the smallest optimum with the brute-force
oracle, and checks that Lloyd's algorithm is never below the optimum of the others.
Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-kmeans-1d.toml > target/clustering-kmeans-1d.jsonl
```

| Instance | Points | k | SSE | Microseconds |
|---|---:|---:|---:|---:|
| `line-10-3-0-1.points` | 10 | 3 | 10.6667 | 163.125 |
| `line-1000-8-1e9-1.points` | 1,000 | 8 | 879,168.2998 | 959.958 |
| `line-20000-16-1e12-1.points` | 20,000 | 16 | 1,555,983,310.5413 | 53,429.750 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known value.

## References

- A. Grønlund, K. G. Larsen, A. Mathiasen, J. S. Nielsen, S. Schneider and M. Song,
  "Fast exact k-means, k-medians and Bregman divergence clustering in 1D", 2017,
  https://arxiv.org/abs/1701.07204, for the divide-and-conquer programme.
- H. Wang and M. Song, "Ckmeans.1d.dp: optimal k-means clustering in one dimension by
  dynamic programming", The R Journal 3(2), 2011, for the problem and its dynamic
  programme.
- Y. Hida, X. S. Li and D. H. Bailey, "Library for double-double and quad-double
  arithmetic", 2007, for the double-double addition and multiplication.
