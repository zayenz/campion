# Hamerly's accelerated k-means

Maturity: preview. The module is `campion_clustering::hamerly`, and its id in run
records and `algorithms.toml` is `clustering.hamerly`. The facade reaches it as
`campion::clustering::hamerly` with the default `clustering` feature. Python reaches it
as `campion.clustering.hamerly`, and C++ as
`campion::clustering::hamerly`.

## What it does

`hamerly::solve` takes the same `kmeans::Instance` and options as
[Lloyd's algorithm](clustering-lloyd.md), and returns the same clustering after the same
number of iterations: labels, centroids, cost and statistics are equal, bit for bit, in
`f32` and in `f64`. It gets there with fewer point-centroid distance computations, which
is where Lloyd spends its time when k is large.

`hamerly::Options` is `lloyd::Options`: the seeding, its seed and the iteration cap, with
the same defaults, and `hamerly::solve_from` starts from the caller's initial centres as
`lloyd::solve_from` does. The result is reported as feasible, because it is Lloyd's local
optimum.

## The algorithm

Hamerly's method (SDM 2010) runs Lloyd's iterations and keeps, for each point, an upper
bound u on its distance to its own centroid and a lower bound l on its distance to every
other centroid, and for each centroid the distance to its nearest other centroid. In
each assignment step:

1. The point keeps its cluster without any distance computation if u is below the larger
   of l and that centroid's distance to its nearest other centroid less u.
2. Otherwise u is tightened to the exact distance to its own centroid, and the test is
   repeated.
3. Otherwise the point is compared with every centroid, by the same code and tie rule as
   Lloyd, and its bounds are set from the nearest and second-nearest distances.

After the centroids move, each u grows by the distance its own centroid moved and each l
shrinks by the largest distance any other centroid moved. The empty-cluster repair and
the centroid update are Lloyd's own code. When the repair moves points, every bound is
reset, and the next step compares every point with every centroid.

Lloyd compares squared distances rounded to the coordinate type, so the bounds allow for
rounding. Every distance that feeds a bound, and every bound update, is widened by a
relative allowance of (d + 8) times the coordinate type's epsilon and an absolute
allowance for underflow, and a point is skipped only if its own centroid stays strictly
nearer after the worst rounding. Near ties, and distances whose squares underflow or
overflow the coordinate type, are always recomputed. A skipped point would therefore
have kept its cluster under Lloyd's rule too.

Each iteration takes O(n·d + k²·d) time plus the distances that the bounds do not avoid,
at most O(n·k·d), and O(n) extra space for the bounds. The run record counts completed
iterations as search nodes, as for Lloyd. The tighter of `Limits::nodes` and
`Options::max_iterations` applies. A zero node budget returns `Unknown`.

## Checking a result

The result is a `kmeans::Clustering`, which the `kmeans::Instance` checker accepts as for
Lloyd: it recomputes the partition SSE from the labels and the points alone.

Tests run Hamerly and Lloyd with every seeding, on overlapping Gaussian mixtures with 16
clusters and on uniform points, in `f32` and `f64`, and on repeated points that force the
empty-cluster repair. After every iteration the two reports are equal. On a Gaussian
mixture of 4,000 points with 16 clusters, Hamerly computes fewer than half Lloyd's
point-centroid distances. An iteration cap and an expired time limit each return a
clustering the checker accepts.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kmeans crates/campion-clustering/tests/fixtures/two-pairs.points -k 2 --seed 1 --algorithm hamerly
```

```text
status: Feasible
cost: 1
labels: 0 0 1 1
centroids: 0 0.5; 10 10.5
```

`--algorithm hamerly` takes the options of Lloyd: `-k`, `--seeding`, `--seed`,
`--initial-centres`, `--max-iterations`, `--time-limit` and `--json`, which
[Lloyd's page](clustering-lloyd.md#command-line) describes. The record's solver id is
`clustering.hamerly`, and its configuration and solution are those of Lloyd.

## Rust

```rust
use campion_clustering::kmeans::Instance;
use campion_clustering::{Points, hamerly};
use campion_core::{Limits, SolutionChecker};

// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
let instance = Instance::new(points.view(), 2)?;

let report = hamerly::solve(&instance, hamerly::Options::default(), Limits::default())?;
let clustering = report.outcome.solution().unwrap();
assert_eq!(clustering.cost(), 1.0);
assert_eq!(instance.check(clustering), Ok(()));
```

## Python

`campion.clustering.hamerly` takes the arguments of `campion.clustering.lloyd` and
returns the same clustering:

```python
import gecode_iris as iris
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

result = clustering.hamerly(points, 2, seed=1)
print(result.labels, result.centroids.tolist(), result.cost)
```

```text
[0 0 1 1] [[0.0, 0.5], [10.0, 10.5]] 1.0
```

The points are an `(n, d)` NumPy array of `float32` or `float64`, which the solver reads
in place when it is aligned and C-contiguous. It copies other layouts. Any other dtype
raises `TypeError`.
The labels are an `int64` array, the centroids a `(k, d)` array of the points' dtype, and
the cost a `float`, all exactly as in Rust and on the command line. The solve releases the
GIL, and Python has no limits and no checker.

## C++

`campion::clustering::hamerly` and `hamerly_from` take the arguments of `lloyd` and
`lloyd_from` and return the same clustering:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();

auto result = clustering::hamerly(points->coordinates(), points->point_count(), points->dimension(), 2,
                                  clustering::Seeding::GreedyKMeansPlusPlus, 1, 300).ok().value();
// result->labels() holds 0 0 1 1, result->centroids() 0 0.5 10 10.5, and result->cost() is 1.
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

`benchmarks/clustering-hamerly.toml` holds the instances and options of
`benchmarks/clustering-lloyd.toml`: three overlapping Gaussian mixtures, up to 50,000
points in 8 dimensions with 16 clusters, whose known values are the partition SSE of the
generating components. The manifest test solves each instance, checks the labels with
the checker, recomputes each known value and confirms that Lloyd reports the same cost.
Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-hamerly.toml > target/clustering-hamerly.jsonl
```

| Instance | Points | Dimension | k | SSE | Best bound | Iterations | Microseconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `gaussian-1000-2-4-1.points` | 1,000 | 2 | 4 | 575,891.68 | 819,102.02 | 24 | 780.708 |
| `gaussian-10000-4-8-1.points` | 10,000 | 4 | 8 | 23,392,416.03 | 25,010,796.84 | 25 | 6,760.833 |
| `gaussian-50000-8-16-1.points` | 50,000 | 8 | 16 | 358,206,376.10 | 361,097,436.05 | 10 | 31,015.416 |

All three runs finished with a feasible outcome and no contradiction, with Lloyd's SSE and
iteration count on each.

`benchmarks/clustering-fraenti-hamerly.toml` runs Fränti's clustering basic benchmark
with the instances, options and known values of
`benchmarks/clustering-fraenti-lloyd.toml`, which
[Lloyd's page](clustering-lloyd.md#benchmarks) describes, including the dataset
licence. Hamerly reaches Lloyd's clustering on each set.

These figures were measured in the same way, at commit `ef26b6a0`. To reproduce them, run
this from a clean checkout:

```sh
just bench benchmarks/clustering-fraenti-hamerly.toml > target/clustering-fraenti-hamerly.jsonl
```

| Instance | k | SSE | Best bound | Iterations | Microseconds |
|---|---:|---:|---:|---:|---:|
| `s1.txt` | 15 | 8,917,650,006,651.12 | 8,918,310,266,474.28 | 3 | 2,271.458 |
| `s2.txt` | 15 | 15,938,457,940,186.36 | 13,287,991,342,288.96 | 9 | 2,834.250 |
| `s3.txt` | 15 | 18,744,364,793,948.57 | 16,954,419,374,687.42 | 13 | 3,373.000 |
| `s4.txt` | 15 | 16,874,339,797,345.80 | 15,806,656,525,763.92 | 30 | 5,042.917 |
| `a1.txt` | 20 | 12,146,338,010.55 | 12,148,245,815.68 | 5 | 1,924.208 |
| `a2.txt` | 35 | 22,585,742,425.62 | 20,291,290,989.98 | 8 | 5,763.000 |
| `a3.txt` | 50 | 33,965,302,362.13 | 28,941,256,565.21 | 18 | 12,287.125 |
| `unbalance.txt` | 8 | 214,492,062,847.68 | 214,492,062,847.68 | 1 | 1,364.750 |
| `birch1.txt` | 100 | 102,423,196,562,531.27 | 92,806,788,020,624.03 | 70 | 463,617.667 |
| `birch2.txt` | 100 | 501,836,169,673.69 | 456,725,116,283.72 | 12 | 325,926.708 |
| `dim032.txt` | 16 | 232,535.11 | 232,535.11 | 1 | 1,442.417 |
| `dim064.txt` | 16 | 216,993.53 | 216,993.53 | 1 | 3,555.459 |

All twelve runs finished with a feasible outcome and no contradiction, with Lloyd's SSE and
iteration count on each set. Hamerly took less time than Lloyd on Birch1 and Birch2, the
sets with 100 clusters; on the other sets the two single runs differ by at most a few
milliseconds in either direction.

## References

- G. Hamerly, Making k-means even faster, SIAM International Conference on Data Mining,
  2010.
- S. P. Lloyd, Least squares quantization in PCM, IEEE Transactions on Information
  Theory 28, 1982.
