# Lloyd's algorithm for k-means

Maturity: preview. The module is `campion_clustering::lloyd`, and its id in run
records and `algorithms.toml` is `clustering.lloyd`. The facade reaches it as
`campion::clustering::lloyd` with the default `clustering` feature. Python reaches it
as `campion.clustering.lloyd`, and C++ as
`campion::clustering::lloyd`.

## What it does

`lloyd::solve` takes a `campion_clustering::kmeans::Instance`, n points in d dimensions
and a number of clusters k between 1 and n, and splits the points into k clusters. It
returns a `kmeans::Clustering`: a label in `0..k` per point, and the trained centroids,
which for Lloyd are the means of the clusters.

The objective is the partition SSE: the sum of squared Euclidean distances from each
point to the mean of its cluster. Lloyd's algorithm finds a local optimum of it, not
necessarily the global one, so it reports the result as feasible. Points may have `f32`
or `f64` coordinates. Sums and the reported SSE are always `f64`.

[Hamerly's algorithm](clustering-hamerly.md) gives the same iterates with fewer distance
computations.

`lloyd::Options` holds the seeding, its seed and the iteration cap. The default is greedy
k-means++ with seed 0 and at most 300 iterations, as in scikit-learn. A seed gives the
same result on every platform and in every release. `lloyd::solve_from` starts from
initial centres that the caller chooses instead, as `kmeans::seeding::Centres`: k
distinct points, the first giving the first centroid.

## The algorithm

1. The seeding chooses k distinct points as the initial centroids:
   - `uniform`: k points uniformly at random, without replacement;
   - `k-means++`: the first point uniformly, and each further one with a chance
     proportional to its squared distance to the nearest centre chosen so far (Arthur
     and Vassilvitskii);
   - `greedy-k-means++`: at each step after the first, 2 + ⌊ln k⌋ candidates drawn as by
     k-means++, keeping the one that leaves the least total squared distance, as
     scikit-learn does.
2. The assignment step moves each point to its nearest centroid. A point keeps its
   cluster while that centroid is among the nearest, and otherwise takes the nearest of
   lowest index.
3. An empty cluster, in index order, takes the point farthest from its centroid, the
   lowest index first on ties, from a cluster with a member to spare. So no cluster ends
   empty.
4. The update step moves each centroid to the mean of its cluster, summed in `f64`.
5. Steps 2 to 4 repeat until no point moves, at the iteration cap, or when the time
   limit has passed after an iteration.

Each iteration takes O(n·k·d) time. The run record counts completed iterations as
search nodes. In Rust, the smaller of `Limits::nodes` and `Options::max_iterations`
caps the iterations. A zero node budget returns `Unknown`. Once an iteration
has completed, a stopped run returns a clustering that the checker accepts.

## Checking a result

`kmeans::Instance` implements `campion_core::SolutionChecker` with the clustering as the
assignment. The checker confirms that there is one label per point, each below k, and
k × d centroids, and recomputes the partition SSE from the labels and the points alone.
The centroids do not affect the cost. Lloyd reports the cost by the same computation, so
the two agree exactly.

## The oracle

`campion_clustering::brute_force` tries every partition into exactly k non-empty
clusters, for up to 12 points; [its page](clustering-brute-force.md) describes it.

Tests run Lloyd with every seeding on generated uniform points, 3, 5 and 8 points with 1
to 4 clusters, in `f32` and `f64`. Every result passes the checker and is never below the
oracle's optimum. On well-separated Gaussian mixtures of 9 points in 3 clusters, Lloyd
reaches the optimum.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kmeans crates/campion-clustering/tests/fixtures/two-pairs.points -k 2 --seed 1
```

```text
status: Feasible
cost: 1
labels: 0 0 1 1
centroids: 0 0.5; 10 10.5
```

`campion clustering kmeans` reads a points file, which `campion_clustering::formats`
describes: one point per line, its coordinates separated by spaces or tabs, as in
Fränti's clustering benchmark files. It reads TEXMEX `.fvecs` and `.bvecs` and
big-ann-benchmarks `.fbin` files as `f32` points. The file may be compressed as `.gz`,
`.xz` or `.zst`. It needs an extension; any extension other than those three reads as a
points file, and instances use `.points`. `--rows` reads only the first that many
points, and a manifest entry takes the same `rows` in its `options`.

`-k` gives the number of clusters. `--seeding` takes `uniform`, `k-means++` or
`greedy-k-means++`, `--seed` the seed and `--max-iterations` the cap, each with the
default above. `--initial-centres` takes k point indices, counted from zero and
separated by commas, to start from instead of seeding. `--time-limit` stops the run after an iteration once that many seconds
have passed. The `labels` line gives each point's cluster, counted from zero, and the
`centroids` line the centroids, separated by semicolons.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. The record's certificate holds the `labels` and the `centroids`, one array per
cluster, and its solver configuration the clusters, the rows, the seeding and the cap.
With initial centres, the configuration holds them as `initial_centres`, separated by
spaces, in place of the seeding, and the record has no seed. A
file that cannot be read, more clusters than points, and points too far apart for the
arithmetic print an error and exit with code 1. Zero clusters exits with code 2.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::kmeans::Instance;
use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::{Points, lloyd};
use campion_core::{Limits, SolutionChecker};

// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
let instance = Instance::new(points.view(), 2)?;
let options = lloyd::Options { seeding: Seeding::KMeansPlusPlus, seed: 7, ..lloyd::Options::default() };

let report = lloyd::solve(&instance, options, Limits::default())?;
let clustering = report.outcome.solution().unwrap();
assert_eq!(clustering.cost(), 1.0);
assert_eq!(instance.check(clustering), Ok(()));
```

## Python

```python
import gecode_iris as iris
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

result = clustering.lloyd(points, 2, seed=1)
print(result.labels, result.centroids.tolist(), result.cost)
```

```text
[0 0 1 1] [[0.0, 0.5], [10.0, 10.5]] 1.0
```

The keyword arguments `seeding`, `seed`, `max_iterations` and `initial_centres` are the
options above, with the same defaults; `max_iterations=None` runs until no point moves.
The points are an `(n, d)` NumPy array of `float32` or `float64`, which the solver reads
in place when it is aligned and C-contiguous. It copies other layouts. Any other dtype
raises `TypeError`.
The labels are an `int64` array, the centroids a `(k, d)` array of the points' dtype, and
the cost a `float`, all exactly as in Rust and on the command line. The solve releases the
GIL, and Python has no limits and no checker.

## C++

`campion::clustering::lloyd` takes the seeding, the seed and an optional iteration cap,
`std::nullopt` running until no point moves. `lloyd_from` starts from initial centres
instead:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();

auto result = clustering::lloyd(points->coordinates(), points->point_count(), points->dimension(), 2,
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

`benchmarks/clustering-lloyd.toml` holds three Gaussian mixtures generated by
`campion_clustering::generators::gaussian_mixture`, with overlapping components: 1,000
points in 2 dimensions and 4 clusters, 10,000 in 4 dimensions and 8 clusters, and 50,000
in 8 dimensions and 16 clusters. Each entry's options give k and seed 1. The known values
are best bounds: the partition SSE of the generating components, which is a clustering,
so Lloyd may find a lower SSE. The manifest test solves each instance again, checks the
labels with the checker and recomputes each known value from the generated points.
Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-lloyd.toml > target/clustering-lloyd.jsonl
```

| Instance | Points | Dimension | k | SSE | Best bound | Iterations | Microseconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `gaussian-1000-2-4-1.points` | 1,000 | 2 | 4 | 575,891.68 | 819,102.02 | 24 | 587.792 |
| `gaussian-10000-4-8-1.points` | 10,000 | 4 | 8 | 23,392,416.03 | 25,010,796.84 | 25 | 4,974.625 |
| `gaussian-50000-8-16-1.points` | 50,000 | 8 | 16 | 358,206,376.10 | 361,097,436.05 | 10 | 31,211.417 |

All three runs finished with a feasible outcome and no contradiction, each below its best
bound.

`benchmarks/clustering-fraenti-lloyd.toml` runs Fränti's clustering basic benchmark,
<https://cs.uef.fi/sipu/datasets/>: S1–S4, A1–A3, Unbalance, Birch1, Birch2, DIM032 and
DIM064, with k set to each set's stated number of clusters and seed 1. The dataset page
states no licence, only that users cite the benchmark paper and each set's original
article, so `campion-bench` fetches the files and they are never committed. No SSE value
is published for them, so each known value is a best bound: the partition SSE of the
partition that the set's ground-truth centroids induce, as the checker computes it. The
manifest's header names each ground-truth file. Unbalance, Birch1 and Birch2 also name
theirs as the entry's ground truth, so their records hold the ARI and NMI of Lloyd's
labels against that partition.

These figures were measured in the same way, at commit `ef26b6a0`. To reproduce them, run
this from a clean checkout:

```sh
just bench benchmarks/clustering-fraenti-lloyd.toml > target/clustering-fraenti-lloyd.jsonl
```

| Instance | k | SSE | Best bound | Iterations | Microseconds |
|---|---:|---:|---:|---:|---:|
| `s1.txt` | 15 | 8,917,650,006,651.12 | 8,918,310,266,474.28 | 3 | 2,023.709 |
| `s2.txt` | 15 | 15,938,457,940,186.36 | 13,287,991,342,288.96 | 9 | 2,709.417 |
| `s3.txt` | 15 | 18,744,364,793,948.57 | 16,954,419,374,687.42 | 13 | 2,805.250 |
| `s4.txt` | 15 | 16,874,339,797,345.80 | 15,806,656,525,763.92 | 30 | 5,384.000 |
| `a1.txt` | 20 | 12,146,338,010.55 | 12,148,245,815.68 | 5 | 1,653.667 |
| `a2.txt` | 35 | 22,585,742,425.62 | 20,291,290,989.98 | 8 | 6,487.250 |
| `a3.txt` | 50 | 33,965,302,362.13 | 28,941,256,565.21 | 18 | 14,545.125 |
| `unbalance.txt` | 8 | 214,492,062,847.68 | 214,492,062,847.68 | 1 | 1,267.667 |
| `birch1.txt` | 100 | 102,423,196,562,531.27 | 92,806,788,020,624.03 | 70 | 630,722.041 |
| `birch2.txt` | 100 | 501,836,169,673.69 | 456,725,116,283.72 | 12 | 353,449.167 |
| `dim032.txt` | 16 | 232,535.11 | 232,535.11 | 1 | 1,623.625 |
| `dim064.txt` | 16 | 216,993.53 | 216,993.53 | 1 | 4,031.042 |

All twelve runs finished with a feasible outcome and no contradiction. Lloyd reaches the
ground truth's SSE on Unbalance, DIM032 and DIM064, goes slightly below it on S1 and A1,
and stops in a worse local optimum on the other seven sets, by 7% on S4 up to 20% on
S2.

## References

- S. P. Lloyd, Least squares quantization in PCM, IEEE Transactions on Information
  Theory 28, 1982.
- D. Arthur and S. Vassilvitskii, k-means++: the advantages of careful seeding, SODA
  2007.
- F. Pedregosa et al., Scikit-learn: machine learning in Python, Journal of Machine
  Learning Research 12, 2011, for greedy k-means++ and the defaults.
- P. Fränti and S. Sieranoja, K-means properties on six clustering benchmark datasets,
  Applied Intelligence 48, 2018, and https://cs.uef.fi/sipu/datasets/ for the file
  layout.
