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

## Assignment kernel

The assignment step compares each point with every centroid. The kernel in
`campion_clustering::kmeans::kernel` does this a chunk of 1,024 points at a time. Before
each pass it copies the centroids into blocks of 8, each block stored dimension by
dimension, and groups the blocks into tiles of 32 KiB of coordinates. That is 64
centroids at d = 128 in `f32` and 32 in `f64`. For each tile, every point of the chunk
meets the tile's centroids while the tile stays in the level-one cache. A point's
distances to the 8 centroids of a block are 8 independent sums, which the compiler
turns into vector instructions on the M1. The centroids after the last full block,
fewer than 8, are compared one at a time.

The results have the same bits as the earlier kernel, which compared each point with
the centroids one by one. Each distance still adds the squared coordinate differences
from zero in ascending dimension order, and Rust does not fuse the multiply and the add.
Each point meets the labels in ascending order. It keeps its current label unless
another centroid is strictly nearer, and it takes the lowest label among equally near
ones. Chunks and their sums are unchanged, so parallel runs still give the same bits as
serial ones. Tests compare the kernel with a copy of the old scan on inputs with many
exact ties, in `f32` and `f64`, on one and three threads, and compare whole Lloyd runs.
The release CLI gave identical records, apart from times, before and after the change:
Lloyd, Hamerly and mini-batch on the first 100,000 SIFT rows with k = 4096, and Lloyd
on Birch1 with k = 1024 and on DIM032 with k = 16.

Lloyd's assignment uses the kernel, as do the final labelling pass of mini-batch and
e-means and the matching of their batches. Hamerly's rescans of single points still
use the per-point scan, because they also need the second-nearest distance.

**Workload.** The bench `crates/campion-clustering/benches/assignment.rs` times one
Lloyd iteration from uniform seeds. That includes the seeding, the centroid update and
the SSE, which take time linear in the points. It covers k in {2, 16, 128, 1024, 4096}
and d in {2, 16, 128}, in `f32` and `f64`. Points come from a Gaussian mixture of 100
components, n = clamp(2^28 / (k · d), 4,096, 131,072). Each cell takes the median of
five samples. A serial pass runs on a rayon pool of one thread, and a parallel pass on
the global pool of 10 threads. The CLI run clusters the first 100,000 rows of SIFT1M's
`sift_base.fvecs` with Lloyd, k = 4096, uniform seeding, seed 0 and 2 iterations, on
all cores.

**Protocol.** The before and after builds are the code before and after the change
that tiled the kernel, on top of commit `ceeaa046`, with the default release profile
and rustc 1.98.1. They ran on an Apple M1 Max with 10 cores, on macOS. The machine was
shared and heavily loaded: the load average was between 395 and 448 throughout, so the
absolute times are indicative only. The bench ran in three rounds in the orders before
then after, after then before, and before then after. The ratio for a cell is the
after median divided by the before median of the same round. The CLI ran three times
with each build, alternating.

A limit was fixed before measuring. The kernel would be kept only if two conditions
held. First, the serial cells with k of 1024 or 4096 and d of 16 or 128 had a median
ratio of at most 0.85 in both types, with every round below 1.0, and so did the SIFT
run. Second, no other cell had a median ratio above 1.05 with all three rounds above
1.0.

**Results.** Median ratio over the three rounds, with the lowest and highest round in
brackets. Below 1 is faster.

| k | d | Serial `f32` | Serial `f64` | Parallel `f32` | Parallel `f64` |
|---:|---:|---|---|---|---|
| 2 | 2 | 0.33 (0.26–0.53) | 1.08 (1.07–1.10) | 0.70 (0.43–0.91) | 0.96 (0.48–1.11) |
| 2 | 16 | 0.91 (0.65–1.16) | 1.10 (1.03–1.42) | 1.63 (1.01–1.74) | 0.74 (0.52–0.78) |
| 2 | 128 | 0.95 (0.54–1.41) | 0.87 (0.79–2.46) | 1.04 (0.73–1.63) | 0.95 (0.68–1.00) |
| 16 | 2 | 0.97 (0.93–3.76) | 1.03 (1.00–2.45) | 0.85 (0.49–3.88) | 1.02 (0.70–1.16) |
| 16 | 16 | 1.07 (0.26–1.35) | 0.57 (0.46–0.98) | 0.95 (0.38–2.05) | 0.72 (0.51–1.18) |
| 16 | 128 | 0.28 (0.27–0.39) | 0.33 (0.24–0.95) | 0.65 (0.62–0.75) | 0.74 (0.57–0.86) |
| 128 | 2 | 0.63 (0.13–0.71) | 0.42 (0.25–0.80) | 0.93 (0.72–0.96) | 0.76 (0.59–0.81) |
| 128 | 16 | 0.62 (0.43–0.70) | 0.64 (0.44–0.76) | 0.74 (0.58–0.89) | 0.82 (0.76–0.84) |
| 128 | 128 | 0.20 (0.12–0.21) | 0.21 (0.18–0.21) | 0.44 (0.27–0.65) | 0.43 (0.41–0.70) |
| 1,024 | 2 | 0.45 (0.42–0.60) | 0.48 (0.40–0.51) | 0.73 (0.70–1.11) | 0.69 (0.66–0.74) |
| 1,024 | 16 | 0.41 (0.29–0.56) | 0.46 (0.43–0.64) | 0.67 (0.58–1.19) | 0.51 (0.44–0.73) |
| 1,024 | 128 | 0.18 (0.17–0.22) | 0.19 (0.15–0.22) | 0.15 (0.08–0.18) | 0.20 (0.10–0.26) |
| 4,096 | 2 | 0.41 (0.38–0.84) | 0.36 (0.31–0.47) | 0.51 (0.43–0.76) | 0.51 (0.41–0.82) |
| 4,096 | 16 | 0.37 (0.26–0.47) | 0.44 (0.39–0.52) | 0.34 (0.34–0.81) | 0.55 (0.20–0.70) |
| 4,096 | 128 | 0.19 (0.16–0.33) | 0.20 (0.14–0.25) | 0.18 (0.13–0.25) | 0.21 (0.19–0.32) |

The serial cells that the first condition names took these times, in milliseconds. Each
figure is the median of the three rounds' medians, with the lowest and highest round in
brackets.

| Type | k | d | Before | After |
|---|---:|---:|---:|---:|
| `f32` | 1,024 | 16 | 539 (230–602) | 158 (128–244) |
| `f32` | 1,024 | 128 | 2,074 (1,167–2,665) | 364 (262–456) |
| `f32` | 4,096 | 16 | 545 (256–651) | 166 (121–203) |
| `f32` | 4,096 | 128 | 9,857 (4,184–10,500) | 1,650 (1,382–1,871) |
| `f64` | 1,024 | 16 | 692 (647–712) | 321 (275–454) |
| `f64` | 1,024 | 128 | 2,933 (1,758–3,172) | 484 (389–567) |
| `f64` | 4,096 | 16 | 619 (456–658) | 260 (237–269) |
| `f64` | 4,096 | 128 | 11,120 (7,493–12,860) | 1,892 (1,862–2,250) |

The SIFT run took a median 44.7 s before (42.6–46.2 s) and 9.1 s after (8.8–10.0 s).
The ratios of the three rounds were 0.213, 0.217 and 0.198, a median of 0.213.

The first condition held: those cells' median ratios were 0.18 to 0.46, every round was
below 1.0, and the SIFT ratio was 0.213. The second condition did not hold, because
three cells with k = 2 were slower in all three rounds:

- serial `f64`, d = 2: rounds 1.08, 1.07 and 1.10, median 1.08, on passes of 13 to
  14 ms;
- serial `f64`, d = 16: rounds 1.42, 1.03 and 1.10, median 1.10, on passes of 14 to
  15 ms;
- parallel `f32`, d = 16: rounds 1.63, 1.74 and 1.01, median 1.63. In the first
  version's measurement this cell's rounds were 4.84, 0.40 and 1.25.

At k = 2 every centroid is outside a full block, so the kernel does the same arithmetic
as before. What it adds there is a record of each point's scan and a second walk over
each chunk's points. The kernel was kept despite these three cells because of the gains
at larger k, where an assignment pass costs most.

This is the second version measured. The first used blocks of 16 centroids and padded
the last block with zeros. It was measured in the same way, at load averages between
371 and 404, without the SIFT run. Its serial cells with k of 1024 or 4096 and d of 16
or 128 had median ratios of 0.11 to 0.73. It was slower at k = 2, with serial medians
of 1.10 to 1.71 in `f64` and 1.37 in `f32` at d = 16, and in the serial `f64` cell with
k = 16 and d = 2, with a median of 1.10. The second version leaves the last partial
block out of the blocks and uses blocks of 8.

To reproduce, build both versions and run, in each checkout:

```sh
cargo bench -p campion-clustering --bench assignment
cargo build --release -p campion-cli
target/release/campion clustering kmeans sift_base.fvecs --rows 100000 -k 4096 \
    --algorithm lloyd --seeding uniform --seed 0 --max-iterations 2 --json
```

For the before version, take `crates/campion-clustering/src/kmeans/kernel.rs` from
commit `ceeaa046` and delete `crates/campion-clustering/src/kmeans/kernel/tests.rs`.
The SIFT time is `statistics.elapsed_seconds` in the JSON record.

## Restarts

Best-of-r runs Lloyd from r seeds and keeps the lowest partition SSE. It was measured on
the Fränti sets against single runs in two ways. In the matched-work comparison, the r
restarts of a group together may make no more assignment passes than the cap of the
single run they are compared with. In the cost-of-quality comparison, each restart may make as many
passes as a single run, so a group may make r times as many. An assignment pass assigns
every point to its nearest centroid, n·k distances. A run that stops because no point
moved has made one pass more than its iteration count, the pass that found nothing to
move; a run stopped by its cap has made as many passes as iterations, so a cap of c
iterations allows at most c passes. The comparison counts passes, not time, because the
machine was shared and heavily loaded.

The runs used commit `32725e0b`, the release build and the default greedy k-means++
seeding, seeds 1 to 160 on each set:

- Single runs: each seed with the default cap of 300 iterations, which no run reached.
  For each set, c is the nearest-rank 90th percentile of their pass counts, the 144th
  of the 160 sorted counts.
- Matched work: each seed capped at c iterations as the single run, and each seed again
  capped at ⌊c/r⌋ iterations as a restart, for r = 2 and 4, in groups of r consecutive
  seeds (1–2, 3–4, and so on). A group makes at most c passes in total. Unbalance,
  DIM032 and DIM064 are left out, because their c of 3, 2 and 2 leaves at most one pass
  per restart.
- Cost of quality: each seed capped at c iterations, in groups of r consecutive seeds
  for r = 4 (40 groups) and r = 16 (10 groups), so a group may make r·c passes. A single
  run given r·c passes reaches the same SSE as with the cap of 300, except on Unbalance,
  where 7 runs of 160 need more than 4·3 passes and 1 more than 16·3. The single runs
  there were repeated with caps of 12 and 48, which leaves the median and best SSE
  unchanged.

To reproduce them, run this from a clean checkout of that commit, with the k and the
cached file name of each set from the manifest:

```sh
cargo build --release --locked -p campion-cli -p campion-bench
target/release/campion-bench benchmarks/clustering-fraenti-lloyd.toml > target/clustering-fraenti-lloyd.jsonl
target/release/campion clustering kmeans target/bench-cache/<sha256>-<set>.txt -k <k> --seed <seed> --max-iterations <cap> --json
```

The first command builds the binaries, the second fetches and checks the files, and the
third runs once for each set, seed and cap; the SSE is the record's `solution.cost` and
the iteration count its `statistics.nodes`.

Single runs with the cap of 300:

| Set | k | Ground truth's SSE | Median SSE | Best SSE | Median passes | c |
|---|---:|---:|---:|---:|---:|---:|
| S1 | 15 | 8,918,310,266,474.28 | 8,917,659,579,893.58 | 8,917,615,616,867.26 | 4 | 13 |
| S2 | 15 | 13,287,991,342,288.96 | 13,279,415,654,075.47 | 13,279,109,490,729.70 | 10 | 25 |
| S3 | 15 | 16,954,419,374,687.42 | 18,612,131,788,875.62 | 16,889,604,935,764.30 | 17 | 32 |
| S4 | 15 | 15,806,656,525,763.92 | 16,133,460,513,773.90 | 15,703,206,515,863.22 | 23 | 46 |
| A1 | 20 | 12,148,245,815.68 | 14,123,288,657.72 | 12,146,257,522.26 | 10 | 20 |
| A2 | 35 | 20,291,290,989.98 | 22,559,714,121.29 | 20,286,736,641.65 | 12 | 21 |
| A3 | 50 | 28,941,256,565.21 | 33,107,800,622.57 | 28,937,415,099.69 | 13 | 19 |
| Unbalance | 8 | 214,492,062,847.68 | 214,492,062,847.68 | 214,492,062,847.68 | 3 | 3 |
| Birch1 | 100 | 92,806,788,020,624.03 | 100,121,331,645,031.22 | 92,772,902,822,119.38 | 58 | 99 |
| Birch2 | 100 | 456,725,116,283.72 | 506,411,585,931.23 | 456,724,496,349.74 | 24 | 43 |
| DIM032 | 16 | 232,535.11 | 232,535.11 | 232,535.11 | 2 | 2 |
| DIM064 | 16 | 216,993.53 | 216,993.53 | 216,993.53 | 2 | 2 |

### Matched work

Median and best SSE of single runs capped at c passes and of best-of-r groups whose
restarts are capped at ⌊c/r⌋ passes each:

| Set | c | Single: median | Single: best | r = 2: median | r = 2: best | r = 4: median | r = 4: best |
|---|---:|---:|---:|---:|---:|---:|---:|
| S1 | 13 | 8,917,659,579,893.58 | 8,917,615,616,867.26 | 8,917,650,006,651.12 | 8,917,615,616,867.26 | 8,917,650,006,651.12 | 8,917,615,616,867.26 |
| S2 | 25 | 13,279,445,128,160.21 | 13,279,109,490,729.70 | 13,279,318,158,087.45 | 13,279,109,490,729.70 | 13,279,250,671,164.16 | 13,279,109,490,729.70 |
| S3 | 32 | 18,623,932,533,168.51 | 16,889,604,935,764.30 | 16,890,385,632,775.10 | 16,889,604,935,764.30 | 16,891,018,336,542.32 | 16,889,815,750,866.06 |
| S4 | 46 | 16,556,382,938,539.65 | 15,703,206,515,863.22 | 15,707,170,432,364.38 | 15,703,206,515,863.22 | 15,710,547,864,412.26 | 15,703,641,834,113.54 |
| A1 | 20 | 14,133,022,363.46 | 12,146,257,522.26 | 12,146,338,010.55 | 12,146,257,522.26 | 12,146,338,010.55 | 12,146,257,522.26 |
| A2 | 21 | 22,567,285,373.80 | 20,286,736,641.65 | 22,353,058,202.37 | 20,286,736,641.65 | 22,164,250,649.41 | 20,286,736,641.65 |
| A3 | 19 | 33,116,355,875.99 | 28,937,415,099.69 | 31,312,113,548.78 | 28,937,415,099.69 | 31,158,291,797.24 | 28,939,294,885.82 |
| Birch1 | 99 | 100,136,779,103,807.12 | 92,772,902,822,119.38 | 97,865,135,477,267.89 | 92,772,902,822,119.38 | 97,716,773,556,722.22 | 95,041,361,065,835.33 |
| Birch2 | 43 | 506,411,585,931.23 | 456,724,496,349.74 | 499,467,077,148.41 | 456,724,496,349.74 | 498,356,088,109.99 | 456,724,496,349.74 |

Passes really used, as the mean over single runs and over groups:

| Set | Single | r = 2 (cap per restart) | r = 4 (cap per restart) |
|---|---:|---:|---:|
| S1 | 5.7 | 9.0 (6) | 12.0 (3) |
| S2 | 12.7 | 19.1 (12) | 23.7 (6) |
| S3 | 18.2 | 28.7 (16) | 32.0 (8) |
| S4 | 25.9 | 40.7 (23) | 44.0 (11) |
| A1 | 11.0 | 16.9 (10) | 20.0 (5) |
| A2 | 12.5 | 18.5 (10) | 20.0 (5) |
| A3 | 13.1 | 17.5 (9) | 16.0 (4) |
| Birch1 | 62.8 | 93.1 (49) | 95.9 (24) |
| Birch2 | 25.2 | 37.0 (21) | 39.0 (10) |

### Cost of quality

Median and best SSE of best-of-r groups whose restarts are each capped at c passes, with
the mean passes that a group used beside the mean of a single run with the cap of 300:

| Set | Median, r = 4 | Median, r = 16 | Best, r = 4 and 16 | Mean passes: single, r = 4, r = 16 |
|---|---:|---:|---:|---:|
| S1 | 8,917,615,616,867.26 | 8,917,615,616,867.26 | 8,917,615,616,867.26 | 6.6, 22.6, 90.4 |
| S2 | 13,279,233,523,688.97 | 13,279,109,490,729.70 | 13,279,109,490,729.70 | 13.3, 51.0, 203.8 |
| S3 | 16,890,025,985,236.13 | 16,889,677,870,355.05 | 16,889,604,935,764.30 | 19.0, 72.6, 290.5 |
| S4 | 15,704,332,882,488.24 | 15,703,626,084,897.47 | 15,703,206,515,863.22 | 27.2, 103.7, 414.7 |
| A1 | 12,146,297,766.40 | 12,146,257,522.26 | 12,146,257,522.26 | 11.9, 44.0, 176.2 |
| A2 | 20,287,175,880.24 | 20,286,736,641.65 | 20,286,736,641.65 | 13.4, 50.0, 200.0 |
| A3 | 30,990,831,567.51 | 28,938,526,936.78 | 28,937,415,099.69 | 13.7, 52.2, 209.0 |
| Unbalance | 214,492,062,847.68 | 214,492,062,847.68 | 214,492,062,847.68 | 3.6, 10.4, 41.7 |
| Birch1 | 97,565,149,668,056.47 | 96,355,984,802,537.47 | 92,772,902,822,119.38 | 65.6, 251.3, 1,005.0 |
| Birch2 | 498,259,390,810.93 | 456,724,496,349.74 | 456,724,496,349.74 | 26.5, 100.7, 402.7 |
| DIM032 | 232,535.11 | 232,535.11 | 232,535.11 | 2.0, 8.0, 32.0 |
| DIM064 | 216,993.53 | 216,993.53 | 216,993.53 | 2.0, 8.0, 32.0 |

### What the figures show

- Seed 1, which the manifest uses, is unlucky on S2: its run there is 20% above the
  ground truth's SSE, while the median single run is 0.1% below it.
- At matched work, the median of best-of-2 and of best-of-4 is at or below the median
  single run on all nine measured sets. On S3, S4 and A1 the median single run capped
  at c is 9.8%, 4.7% and 16.3% above the ground truth's SSE, and the median best-of-2
  and best-of-4 are no more than 0.6% below it. On A2, A3, Birch1 and Birch2 the
  restarts lower the median excess by 1 to 7 percentage points: from 11.2% to 9.2%, from
  14.4% to 7.7%, from 7.9% to 5.3% and from 10.9% to 9.1% with r = 4. On S1 and S2 every
  median is within 0.1% of the ground truth's SSE.
- The cap on the group's total does not make the work equal in practice. A single run
  usually stops before c, and capped restarts rarely do, so the groups used 1.3 to 1.6
  times the passes of a single run for r = 2 and 1.2 to 2.1 times for r = 4. A single
  run cannot spend those passes, because it stops once no point moves. Each restart also
  reseeds: greedy k-means++ with 2 + ⌊ln k⌋ candidates per step computes about as many
  distances as 5 assignment passes for k up to 20, 6 for k = 35 and 50, and 7 for
  k = 100, which the pass counts leave out. With seeding counted, a best-of-4 group on
  S3 costs about 32 + 4·5 = 52 passes against 18 + 5 = 23 for a single run.
- Truncation costs little: with r = 4 the best SSE stays the single runs' best on every
  matched set except S3, S4, A3 and Birch1, where it is up to 2.4% higher (Birch1, with
  24 passes per restart against a median of 58 for a converged run).
- For more work, the cost-of-quality runs show the further gain. The median best-of-4
  with c passes per restart is no more than 0.7% below the ground truth's SSE on S3,
  S4, A1 and A2, and 7.1%, 5.1% and 9.1% above it on A3, Birch1 and Birch2. The median
  best-of-16 is at or below it on all seven except Birch1, which stays 3.8% above. Those
  groups used 3.7 to 3.8 times the passes of a single run for r = 4, and 14.8 to 15.3
  times for r = 16.
- The best SSE over the 160 seeds is the same for single runs and for both restart
  counts in the cost-of-quality runs on every set: the cap of c passes did not cut off
  the run that found it.
- Unbalance, DIM032 and DIM064 gain nothing: 153 of 160 single runs on Unbalance and
  every run on DIM032 and DIM064 are within 0.1% of the best SSE.

The run records and their summaries are kept outside the repository.

### Recommendation

Add a restart count to the options of the k-means solvers that run to convergence,
Lloyd and Hamerly, with a default of 1 so that results and work stay as they are. Under
a shared cap of c passes, splitting the passes over 2 or 4 restarts never raised the
median SSE on the nine sets measured, brought it from 5–16% above the ground truth's
SSE to within 0.6% of it on S3, S4 and A1, and lowered it by 1 to 7 points on A2, A3,
Birch1 and Birch2, though the groups used up to 2.1 times the passes that a single run
really makes, plus a seeding per restart. Paying more, 4 restarts of c passes each,
about four times the passes of a single run, brings the median within 0.7% of the
ground truth's SSE on S3, S4, A1 and A2, and 16 restarts on all of these sets but
Birch1. The option should derive each restart's seed from the caller's seed, keep the
lowest partition SSE with the lowest restart index on ties, and apply the iteration
cap, node budget and time limit to all restarts together, so that a capped or
interrupted run still returns the best clustering found so far. A Rust caller can
already loop over seeds; the option makes restarts available from the command line,
the manifests and the bindings under one limit.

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
