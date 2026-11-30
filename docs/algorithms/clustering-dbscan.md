# DBSCAN

Maturity: preview. The module is `campion_clustering::dbscan`, and its id in run
records and `algorithms.toml` is `clustering.dbscan`. The facade reaches it as
`campion::clustering::dbscan` with the default `clustering` feature. Python reaches it
as `campion.clustering.dbscan`, and C++ as
`campion::clustering::dbscan`.

## What it does

`dbscan::solve` takes a `dbscan::Instance`: a `campion_clustering::Dissimilarity` matrix
over n objects, with `i64` or `f64` costs, a radius `eps` and a count `min_points`. It
labels each object with a cluster or as noise, and returns a `dbscan::Clustering`: each
object's cluster, numbered from zero, or `None` for noise.

The definitions are those of Ester et al. (1996), with scikit-learn's semantics, so
that its `DBSCAN` with `metric="precomputed"` and `min_samples` as `min_points` gives
the same labels:

- Two objects are neighbours when their dissimilarity is **at most** `eps`, so a pair at
  exactly `eps` are neighbours. scikit-learn documents `eps` as "the maximum distance
  between two samples for one to be considered as in the neighborhood of the other".
- An object's neighbourhood **includes the object itself**, so a core object has at
  least `min_points` neighbours counting itself. scikit-learn documents `min_samples` as
  the number of samples in a neighbourhood for a point to be a core point, "this
  includes the point itself". With `min_points` 1 every object is a core object, and an
  isolated one is a cluster of its own.
- Clusters are the connected components of the core objects, two core objects being
  joined when they are neighbours. An object that is not a core object but is a
  neighbour of one is a border object, in the cluster of one such core object. Every
  other object is noise.

`eps` must not be NaN or negative; an infinite `eps` makes every pair neighbours.
`min_points` must be at least one. Otherwise `dbscan::Instance::new` returns an
`InstanceError`.

The cost is the number of noise objects. DBSCAN has no objective, so this is a summary
of the result, as the sum of distances is for shortest paths. The definitions fix the
clusters and the noise, so the result is reported as optimal.

## The algorithm

1. A range query scans an object's row of the matrix for its neighbours, in index order.
   One query per object finds the core objects.
2. The objects are visited in index order. Each core object not yet labelled starts the
   next cluster.
3. The cluster grows depth first from a stack: it pops an object, labels it unless it is
   already labelled, and if it is a core object, runs its range query and pushes its
   unlabelled neighbours in index order.

This is scikit-learn's expansion order, so a border object within `eps` of core objects
of two clusters goes to the cluster that reaches it first, and the clusters are numbered
as scikit-learn numbers them. It takes O(n²) time and O(n) space beyond the matrix. The
run record counts the range queries as search nodes: n, plus one per core object. It
runs to the end whatever the limits.

## Checking a result

`dbscan::Instance` implements `campion_core::SolutionChecker` with the clustering as the
assignment. The checker recomputes the core objects and the components they form from
the matrix alone, and confirms that:

- there is one label per object;
- every core object is in a cluster;
- two core objects joined by a chain of neighbouring core objects share a cluster, and
  two that are not do not, with the clusters numbered from zero without gaps, in any
  order;
- every border object is in the cluster of a core object within `eps` of it;
- every noise object has no core object within `eps`.

DBSCAN's border assignment depends on the visiting order, so the checker accepts any
cluster of a core object within `eps`. It returns the number of noise objects.

Tests check the labels of constructed instances: objects that are all noise, a dense
chain that is one cluster, a pair at exactly `eps` and just beyond it, objects whose
core status depends on counting themselves, and a border object within reach of two
clusters, which the checker accepts in either. They check that the checker rejects a
core object labelled noise, a dense chain split across two clusters, two components
merged into one, a label beyond the clusters, a noise object within `eps` of a core
object, a border object attached to a far core object and a wrong noise count. On
generated Gaussian mixtures with uniform noise and on random `i64` matrices, the checker
accepts DBSCAN's labels, and permuting the objects keeps the noise count.

## Command line

```sh
cargo run --release -p campion-cli -- clustering dbscan crates/campion-clustering/tests/fixtures/repeated-edge.pmed --eps 1.5 --min-points 2
```

```text
status: Optimal
cost: 1
labels: noise 0 0 0
```

`campion clustering dbscan` reads an OR-Library p-median file with the extension
`.pmed`, whose `i64` dissimilarities are the graph's shortest distances and whose p it
ignores, or a points or vector file, whose dissimilarities are the `f64` Euclidean
distances between the points. `--eps` and `--min-points` are required. On a p-median
file `eps` counts as its floor, which keeps the same neighbours, as above, where 1.5
acts as 1. The `labels` line gives each object's cluster, counted from zero, or `noise`.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. The record's certificate holds the `labels`, with `null` for noise, its cost the
number of noise objects, and its solver configuration the `eps` and the `min_points`. A
file that cannot be read prints an error and exits with code 1. A missing option, a
negative or NaN `eps` or a `min_points` of zero exits with code 2.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::dbscan::Instance;
use campion_clustering::{Dissimilarity, dbscan};
use campion_core::SolutionChecker;

// Objects at 0, 1, 2, 10 and 20 on a line.
let entries = [
    0, 1, 2, 10, 20, 1, 0, 1, 9, 19, 2, 1, 0, 8, 18, 10, 9, 8, 0, 10, 20, 19, 18, 10, 0,
];
let matrix = Dissimilarity::from_square(&entries, 5)?;
let instance = Instance::new(&matrix, 1, 2)?;

let report = dbscan::solve(&instance);
let clustering = report.outcome.solution().unwrap();
assert_eq!(clustering.assignment().labels, [Some(0), Some(0), Some(0), None, None]);
assert_eq!(clustering.cost(), 2);
assert_eq!(instance.check(clustering), Ok(()));
```

## Python

`campion.clustering.dbscan` returns each object's cluster as an `int64` array, with -1 for
noise, as scikit-learn does:

```python
import gecode_iris as iris
import numpy as np
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

distances = np.sqrt(((points[:, None, :] - points[None, :, :]) ** 2).sum(axis=2))
print(clustering.dbscan(distances, 1.0, 2))
```

```text
[0 0 1 1]
```

On an `int64` matrix, `eps` counts as its floor, as on the command line. The dissimilarities are a square NumPy array of `int64` or `float64`, checked as
`Dissimilarity::from_square` checks them; any other dtype raises `TypeError`. Results
match Rust and the command line exactly, and the solve releases the GIL. Python has no
checker.

## C++

`campion::clustering::dbscan` takes `eps` in the matrix's type and returns each object's
cluster as an `int64_t`, with -1 for noise:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();
// euclidean_distances stands for the caller's own n × n distances, summed axis by axis.
std::vector<double> distances = euclidean_distances(*points);

auto result = clustering::dbscan(distances, points->point_count(), 1.0, 2).ok().value();
// result->labels() holds 0 0 1 1.
```

The entries are a span of `int64_t` or `double`, an n × n matrix row by row, with n,
checked as `Dissimilarity::from_square` checks them. Indices are `size_t` values, and
labels are `int64_t` values with -1 for noise. Results match Rust and the command line exactly. A refused input is an error
result rather than an exception, a `clustering::ClusteringError`, and a bug is `Panic`.
C++ has no checker.

## Benchmarks

`benchmarks/clustering-dbscan.toml` holds three generated Gaussian mixtures with
uniform noise, of 660 to 2200 points in two and four dimensions, from
`campion_clustering::generators::noisy_gaussian_mixture`, and two generated p-median
matrices of 30 and 60 objects from `random_dissimilarity`. Each entry's options give
`eps` and `min_points`, for example `options = { eps = 3.0, min_points = 5 }`. The
known values are the noise counts of DBSCAN's own runs, whose labels the checker
accepted; the definitions fix them, so they are optima, and the manifest test checks
every entry's labels with the checker again. Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-dbscan.toml > target/clustering-dbscan.jsonl
```

| Instance | eps | min_points | Noise | Range queries | Microseconds |
|---|---:|---:|---:|---:|---:|
| `gaussian-noise-600-2-3-1.points` | 3.0 | 5 | 59 | 1,258 | 1,578.250 |
| `gaussian-noise-2000-2-5-2.points` | 3.0 | 8 | 199 | 4,171 | 14,449.958 |
| `gaussian-noise-1500-4-6-3.points` | 4.0 | 6 | 155 | 3,121 | 7,496.208 |
| `random-30-1-4.pmed` | 10 | 3 | 4 | 55 | 8.917 |
| `random-60-1-5.pmed` | 6 | 4 | 1 | 118 | 27.666 |

All five runs finished with an optimal outcome and no contradiction, and each matched its
known noise count.

## References

- M. Ester, H.-P. Kriegel, J. Sander and X. Xu, A density-based algorithm for
  discovering clusters in large spatial databases with noise, KDD 1996.
- scikit-learn, `sklearn.cluster.DBSCAN`,
  <https://scikit-learn.org/stable/modules/generated/sklearn.cluster.DBSCAN.html>.
