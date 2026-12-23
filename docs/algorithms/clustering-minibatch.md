# Mini-batch k-means

Maturity: preview. The module is `campion_clustering::minibatch`, and its id in run
records and `algorithms.toml` is `clustering.minibatch`. The facade reaches it as
`campion::clustering::minibatch` with the default `clustering` feature. Python reaches it
as `campion.clustering.minibatch`, and C++ as
`campion::clustering::minibatch`.

## What it does

`minibatch::solve` takes a `kmeans::Instance` and trains k centroids on random batches
of points instead of every point, so each batch costs O(b·k·d) for a batch of b points,
whatever the number of points. After training, one full assignment pass labels every
point with its nearest trained centroid. The result is reported as feasible: it is
neither a proven optimum nor, in general, a local optimum of Lloyd's algorithm.

`minibatch::Options` holds the seeding and its seed, as for
[Lloyd's algorithm](clustering-lloyd.md), the batch size and the batch cap,
`max_iterations`. The defaults are greedy k-means++ seeding with seed 0 and 100 batches
of 1,024 points, scikit-learn's batch size.

`solve` returns a `minibatch::Run`, which holds:

- `report`: the `kmeans::Clustering`, with the labels of the final pass and the trained
  centroids, its cost, and statistics that count completed training batches as nodes;
- `training`: the training batches completed and the rows, points with repeats, they
  drew;
- `final_pass`: the rows of the final assignment pass, which is every point.

The trained centroids are not the means of the final clusters. The cost is the
partition SSE of the labels, the sum of squared distances from each point to the mean
of its cluster, which the checker recomputes from the labels. Comparing the trained
centroids with another implementation's needs the nearest-centroid SSE instead, which
Campion does not report.

## The algorithm

It follows Algorithm 1 of Sculley, "Web-scale k-means clustering" (WWW 2010):

1. Choose k initial centres with the seeding, and set every centroid's count to zero.
2. For each batch, draw b points uniformly at random, with replacement.
3. Match every point of the batch to its nearest centroid of lowest index, all against
   the centroids as the batch found them.
4. In batch order, add one to the count c of the point's centroid and move the centroid
   to (1 − 1/c) times itself plus 1/c times the point.
5. After the last batch, give every point its nearest trained centroid of lowest index.

The step 1/c makes each centroid the running mean of the points it has taken, the first
of which replaces its seed. Counts carry over from batch to batch, so the steps shrink
and the centroids settle. The update is computed in `f64` and rounded to the coordinate
type. The batches come from the crate's SplitMix64 generator, seeded with the seed with
its bits flipped by a fixed mask, so the seed gives the same batches on every platform
and in every release, apart from the seeding's draws.

Unlike Lloyd's algorithm, there is no empty-cluster repair: a trained centroid may be
nearest to no point, and its cluster is then empty. The checker accepts such a
clustering, and its cost is that of the non-empty clusters.

Training takes O(t·b·k·d) time for t batches, and the final pass O(n·k·d). Extra space is
O(n + b + k·d), for the labels, the batch and the centroids.

## Limits

One node is one training batch. Training runs `max_iterations` batches or `Limits.nodes`,
whichever is fewer, and `Limits.time` is checked before each batch. A zero node budget,
like a time limit that has already expired, gives no batches at all and labels from the
seeds. The final assignment pass runs whatever the limits, after training, and does not count towards them, so every run labels every point and returns
a clustering the checker accepts. The `training` field and the record's certificate
show how much training happened apart from that pass.

## Checking a result

The result is a `kmeans::Clustering`, which the `kmeans::Instance` checker accepts as for
Lloyd: it recomputes the partition SSE from the labels and the points alone.

Tests check one batch by hand: with centroids 1 and 12, the batch 0, 2, 4, 10 moves the
first centroid 1 → 0 → 1 → 2 and the second to 10, and a second batch with the counts
carried over moves them by 1/2 and 1/4. Another shows that a batch matches its points
before it moves any centroid. Results repeat for a seed in `f32` and `f64`, the checker
accepts each, and none is below the brute-force optimum on small instances. An
iteration cap and an expired time limit each return a feasible clustering of every
point that the checker accepts, with the batches that ran.

## Measured quality

A regression test in `crates/campion-clustering/tests/minibatch.rs` runs a fixed corpus
of Gaussian mixtures from `campion_clustering::generators::gaussian_mixture`, each with k
its number of components. Mini-batch k-means runs 100 batches of 256 points; Lloyd runs
with its defaults, at most 300 iterations. Both use greedy k-means++ seeding with seeds
0, 1 and 2. The table gives mini-batch's partition SSE divided by Lloyd's:

| Points | Dimension | k | Centre range | Deviation | Mixture seed | Seed 0 | Seed 1 | Seed 2 |
| -----: | --------: | -: | -----------: | --------: | -----------: | -----: | -----: | -----: |
| 1,280 | 2 | 4 | 100 | 15 | 1 | 1.000016 | 0.999904 | 1.001386 |
| 5,000 | 4 | 8 | 100 | 20 | 2 | 1.000060 | 1.002722 | 1.000118 |
| 10,000 | 8 | 16 | 100 | 30 | 3 | 1.000199 | 1.001287 | 1.144175 |

These are measurements of this code on this corpus, not a guarantee: another seed,
batch size or data set can give a different ratio, on either side of one. Mini-batch's
SSE is mostly within 0.3% of Lloyd's here, once below it, and once 14% above it, where
Lloyd reached a better local optimum from the same seeds. The test fails if a ratio
changes, so a change to the algorithm's arithmetic or random draws shows up here.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kmeans crates/campion-clustering/tests/fixtures/two-pairs.points -k 2 --seed 1 --algorithm minibatch --batch-size 2 --max-iterations 3
```

```text
status: Feasible
cost: 1
labels: 0 0 1 1
centroids: 0 1; 10 10.500000000000002
training: 3 batches, 6 rows
final pass: 4 rows
```

`--algorithm minibatch` takes `-k`, `--seeding` and `--seed` as Lloyd does, which
[Lloyd's page](clustering-lloyd.md#command-line) describes, and `--batch-size` and
`--max-iterations`, the batch cap, with the defaults above. `--time-limit` stops
training before the next batch once that many seconds have passed. The `centroids` line
gives the trained centroids, here not the clusters' means, and the last two lines the
work of training and of the final pass. `--batch-size` with another algorithm is a usage
error, with exit code 2.

With `--json`, the record's solver configuration holds the clusters, the rows, the
seeding, the `batch_size` and the `max_iterations`, and the record's seed is the seed.
The certificate holds the `labels` and the `centroids`, as for Lloyd, and `training`,
with `batches` and `rows`, and `final_pass`, with `rows`. The statistics count the
training batches as nodes.

## Rust

```rust
use campion_clustering::kmeans::Instance;
use campion_clustering::{Points, minibatch};
use campion_core::{Limits, SolutionChecker};
use std::num::NonZeroUsize;

// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 10.0, 10.0, 10.0, 11.0], 4, 2)?;
let instance = Instance::new(points.view(), 2)?;
let options = minibatch::Options {
    seed: 1,
    batch_size: NonZeroUsize::new(2).unwrap(),
    ..minibatch::Options::default()
};

let run = minibatch::solve(&instance, options, Limits::default())?;
let clustering = run.report.outcome.solution().unwrap();
assert_eq!(clustering.cost(), 1.0);
assert_eq!(instance.check(clustering), Ok(()));
assert_eq!(run.training.rows, 200);
```

## Python

```python
import gecode_iris as iris
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

result = clustering.minibatch(points, 2, seed=1, batch_size=2, max_iterations=3)
print(result.labels, result.centroids.tolist(), result.cost)
```

```text
[0 0 1 1] [[0.0, 1.0], [10.0, 10.500000000000002]] 1.0
```

The keyword arguments `seeding`, `seed`, `batch_size` and `max_iterations` are the
options above, with the same defaults, and the centroids are the trained ones. The result
leaves out the training and final-pass counts. The points are an `(n, d)` NumPy array of `float32` or `float64`, which the solver reads
in place when it is aligned and C-contiguous. It copies other layouts. Any other dtype
raises `TypeError`.
The labels are an `int64` array, the centroids a `(k, d)` array of the points' dtype, and
the cost a `float`, all exactly as in Rust and on the command line. The solve releases the
GIL, and Python has no limits and no checker.

## C++

`campion::clustering::minibatch` takes a `MiniBatchOptions` of the seeding, the seed, the
batch size and the batch cap, both at least one, and returns the trained centroids without
the training and final-pass counts:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();

const clustering::MiniBatchOptions options{
    .seeding = clustering::Seeding::GreedyKMeansPlusPlus, .seed = 1, .batch_size = 2, .max_iterations = 3};
auto result = clustering::minibatch(points->coordinates(), points->point_count(), points->dimension(), 2,
                                    options).ok().value();
// result->centroids() holds 0 1 10 10.500000000000002, and result->cost() is 1.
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

`benchmarks/clustering-minibatch.toml` holds the instances of
`benchmarks/clustering-lloyd.toml`: three overlapping Gaussian mixtures, up to 50,000
points in 8 dimensions with 16 clusters, whose known values are the partition SSE of the
generating components. Each entry's options give k, seed 1, 100 batches and a batch size
of 1,024, so the smallest instance trains for about a hundred epochs and the largest for
about two. The manifest test solves each instance, checks the labels with the checker
and recomputes each known value. Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-minibatch.toml > target/clustering-minibatch.jsonl
```

| Instance | Points | Dimension | k | SSE | Best bound | Batches | Microseconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `gaussian-1000-2-4-1.points` | 1,000 | 2 | 4 | 631,283.39 | 819,102.02 | 100 | 2,130.250 |
| `gaussian-10000-4-8-1.points` | 10,000 | 4 | 8 | 25,520,132.18 | 25,010,796.84 | 100 | 6,149.750 |
| `gaussian-50000-8-16-1.points` | 50,000 | 8 | 16 | 358,216,782.09 | 361,097,436.05 | 100 | 29,640.250 |

All three runs finished with a feasible outcome and no contradiction. The SSE is 9.6% above
Lloyd's on the smallest instance, 9.1% above it on the middle one, where it is also 2% above
the best bound, and within 0.003% of it on the largest.

## References

- D. Sculley, Web-scale k-means clustering, Proceedings of the 19th International
  Conference on World Wide Web (WWW), 2010.
- D. Arthur and S. Vassilvitskii, k-means++: the advantages of careful seeding, SODA
  2007.
- F. Pedregosa et al., Scikit-learn: machine learning in Python, Journal of Machine
  Learning Research 12, 2011, for greedy k-means++ and the default batch size.
