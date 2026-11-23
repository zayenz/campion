# Hamerly's accelerated k-means

Maturity: experimental, on its way to preview. The module is `campion_clustering::hamerly`,
which is its final path, and its id in run records and `algorithms.toml` is
`clustering.hamerly`. A later task records its benchmark results and promotes it with the
other k-means algorithms. The facade reaches it as `campion::clustering::hamerly` with the
`clustering` feature, which is not a default feature. It has no Python or C++ interface
yet.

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
iterations as search nodes, as for Lloyd.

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

## Benchmarks

`benchmarks/clustering-hamerly.toml` holds the instances and options of
`benchmarks/clustering-lloyd.toml`: three overlapping Gaussian mixtures, up to 50,000
points in 8 dimensions with 16 clusters, whose known values are the partition SSE of the
generating components. The manifest test solves each instance, checks the labels with
the checker, recomputes each known value and confirms that Lloyd reports the same cost.
Results are not committed. To run them:

```sh
just bench benchmarks/clustering-hamerly.toml > target/clustering-hamerly.jsonl
```

`benchmarks/clustering-fraenti-hamerly.toml` runs Fränti's clustering basic benchmark
with the instances, options and known values of
`benchmarks/clustering-fraenti-lloyd.toml`, which
[Lloyd's page](clustering-lloyd.md#benchmarks) describes, including the dataset
licence. Hamerly reaches Lloyd's clustering on each set. To run them:

```sh
just bench benchmarks/clustering-fraenti-hamerly.toml > target/clustering-fraenti-hamerly.jsonl
```

## References

- G. Hamerly, Making k-means even faster, SIAM International Conference on Data Mining,
  2010.
- S. P. Lloyd, Least squares quantization in PCM, IEEE Transactions on Information
  Theory 28, 1982.
