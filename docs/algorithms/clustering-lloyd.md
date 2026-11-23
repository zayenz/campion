# Lloyd's algorithm for k-means

Maturity: experimental, on its way to preview. The module is `campion_clustering::lloyd`,
which is its final path, and its id in run records and `algorithms.toml` is
`clustering.lloyd`. A later task records its benchmark results and its cross-checks and
promotes it. The facade reaches it as `campion::clustering::lloyd` with the `clustering`
feature, which is not a default feature. It has no Python or C++ interface yet.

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
search nodes. A stopped run still returns a clustering that the checker accepts.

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

## Benchmarks

`benchmarks/clustering-lloyd.toml` holds three Gaussian mixtures generated by
`campion_clustering::generators::gaussian_mixture`, with overlapping components: 1,000
points in 2 dimensions and 4 clusters, 10,000 in 4 dimensions and 8 clusters, and 50,000
in 8 dimensions and 16 clusters. Each entry's options give k and seed 1. The known values
are best bounds: the partition SSE of the generating components, which is a clustering,
so Lloyd may find a lower SSE. The manifest test solves each instance again, checks the
labels with the checker and recomputes each known value from the generated points.
Results are not committed. The task that promotes the k-means algorithms records their
figures here. To run them:

```sh
just bench benchmarks/clustering-lloyd.toml > target/clustering-lloyd.jsonl
```

`benchmarks/clustering-fraenti-lloyd.toml` runs Fränti's clustering basic benchmark,
<https://cs.uef.fi/sipu/datasets/>: S1–S4, A1–A3, Unbalance, Birch1, Birch2, DIM032 and
DIM064, with k set to each set's stated number of clusters and seed 1. The dataset page
states no licence, only that users cite the benchmark paper and each set's original
article, so `campion-bench` fetches the files and they are never committed. No SSE value
is published for them, so each known value is a best bound: the partition SSE of the
partition that the set's ground-truth centroids induce, as the checker computes it. The
manifest's header names each ground-truth file. To run them:

```sh
just bench benchmarks/clustering-fraenti-lloyd.toml > target/clustering-fraenti-lloyd.jsonl
```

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
