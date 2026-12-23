# DBSCAN

Maturity: preview. The module is `campion_clustering::dbscan`, and its id in run
records and `algorithms.toml` is `clustering.dbscan`. The facade reaches it as
`campion::clustering::dbscan` with the default `clustering` feature. Python reaches it
as `campion.clustering.dbscan`, and C++ as
`campion::clustering::dbscan`. Both reach the [plane path](#points-in-the-plane) as
`dbscan_plane`.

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
clusters and the noise, so `solve` returns the one result. The runner adapter declares the
cost a summary, so its run record shows the status feasible, without a bound.

## The algorithm

1. A range query scans an object's row of the matrix for its neighbours, in index order.
   One query per object finds the core objects.
2. The objects are visited in index order. Each core object not yet labelled starts the
   next cluster.
3. Each core object on the stack supplies one range query. Label every newly
   discovered neighbour immediately and push only core neighbours. Each object
   enters the stack at most once, even when every pair is within the radius.

As in scikit-learn, a border object shared by two clusters goes to the first
cluster that reaches it. The seed order determines the cluster numbers. It takes O(n²) time and O(n) space beyond the matrix. The
run record counts the range queries as search nodes: n, plus one per core object. It
runs to the end: a time limit does not stop it, and the runner refuses a node limit.

## Points in the plane

A matrix holds n² entries, so `dbscan::Instance` serves up to tens of thousands of
objects. For 2-D points, `dbscan::PlaneInstance::new(points, eps, min_points)` takes a
`PointsView` of `f32` or `f64` points in two dimensions instead, builds an R-tree from
`campion-geometry` over them in O(n log n) time, and `dbscan::solve_plane` labels them
with O(n) extra space. It gives exactly the labels that `dbscan::solve` gives over
`Dissimilarity::from_points(points, Distance::Euclidean)` with the same `eps` and
`min_points`, ties and boundary pairs included:

- `eps` is the Euclidean radius, as on the matrix path. The matrix entry of two points
  is the square root of their squared distance, summed in `f64` axis by axis and
  rounded. The plane instance compares squared distances instead: it finds once the
  largest `f64` whose rounded square root is at most `eps`, and two points are
  neighbours when their squared distance, summed by the same code as the matrix's, is at
  most that. A correctly rounded square root never decreases, so both tests accept the
  same pairs.
- The R-tree only narrows the candidates. Each range query asks it for the points in a
  square around the point that reaches a little beyond `eps` on each side, rounded
  outward, so it holds every neighbour, and the test above decides. It uses the box
  query rather than the radius query, whose exact squared distances made each query of
  the 220,000-point benchmark about seventeen times slower.
- The neighbours of each query are sorted, so the clusters grow in the order described
  above and are numbered alike.

`PlaneInstance::new` returns a `PlaneInstanceError`: `Parameter` with the matrix
instance's `InstanceError` for an invalid `eps` or `min_points`, `NotPlanar` for points
in other than two dimensions, which keep the matrix path, and `CoordinateOutOfRange` for
a nonzero `f64` coordinate of magnitude below 2^−480 or above 2^480, outside the range
that `campion-geometry` answers exactly. Every `f32` coordinate is in range.
`PlaneInstance` implements `campion_core::SolutionChecker` with the same checks as the
matrix instance, finding neighbourhoods with its R-tree.

Tests compare the labels of both paths on generated Gaussian mixtures with uniform noise,
in `f64` and `f32`, for several `eps` and `min_points`; on a grid of step 0.1, whose
distances such as 0.3 round either side of an `eps` one unit in the last place away;
and on uniform points, with `eps` zero and infinite.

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
status: Feasible
summary: 1
labels: noise 0 0 0
```

`campion clustering dbscan` reads an OR-Library p-median file with the extension
`.pmed`, whose `i64` dissimilarities are the graph's shortest distances and whose p it
ignores, or a points or vector file, whose dissimilarities are the `f64` Euclidean
distances between the points. Points in two dimensions take the
[plane path](#points-in-the-plane), with the labels of the matrix, and others the
matrix. `--eps` and `--min-points` are required. On a p-median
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

For 2-D points, the plane path takes the points directly:

```rust
use campion_clustering::dbscan::PlaneInstance;
use campion_clustering::{Points, dbscan};

let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 5.0, 5.0], 4, 2)?;
let instance = PlaneInstance::new(points.view(), 1.0, 3)?;
let report = dbscan::solve_plane(&instance);
let labels = &report.outcome.solution().unwrap().assignment().labels;
assert_eq!(labels, &[Some(0), Some(0), Some(0), None]);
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

On an `int64` matrix, Python and NumPy integer radii are exact even above 2⁵³.
A floating-point radius counts as its floor. The dissimilarities are a square NumPy array of
`int64` or `float64`, checked as
`Dissimilarity::from_square` checks them; any other dtype raises `TypeError`. Results
match Rust and the command line exactly, and the solve releases the GIL. Python has no
checker.

For 2-D points, `campion.clustering.dbscan_plane(points, eps, min_points)` takes the
[plane path](#points-in-the-plane) and needs no matrix. It returns the labels that
`dbscan` returns over the points' Euclidean distances, computed in `float64`:

```python
print(clustering.dbscan_plane(points, 1.0, 2))
```

```text
[0 0 1 1]
```

The points are an (n, 2) NumPy array of `float32` or `float64`, read in place when
it is aligned and C-contiguous, as the k-means solvers read theirs. The plane path is
its own function and never chosen by shape, since a 2 × 2 array could be two points
or a matrix. Points of another shape, a coordinate out of the plane instance's range,
an invalid `eps` or a zero `min_points` raise `ValueError`.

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

For 2-D points, `campion::clustering::dbscan_plane` takes the
[plane path](#points-in-the-plane) and needs no matrix. It takes a span of `float` or
`double` coordinates, point by point, read in place, with the point count, the
dimension, which must be two, a `double` `eps` and `min_points`, and returns the
labels that `dbscan` returns over the points' Euclidean distances:

```cpp
auto plane = clustering::dbscan_plane(points->coordinates(), points->point_count(), points->dimension(), 1.0, 2)
                 .ok()
                 .value();
// plane->labels() holds 0 0 1 1.
```

Points in another dimension are `NotPlanar`, and a coordinate outside the plane
instance's range is `CoordinateOutOfRange`.

## Benchmarks

`benchmarks/clustering-dbscan.toml` holds three generated Gaussian mixtures with
uniform noise, of 660 to 2200 points in two and four dimensions, from
`campion_clustering::generators::noisy_gaussian_mixture`, and two generated p-median
matrices of 30 and 60 objects from `random_dissimilarity`. Each entry's options give
`eps` and `min_points`, for example `options = { eps = 3.0, min_points = 5 }`. The
known values are regression values: the noise counts of DBSCAN's own runs, whose
labels the checker accepted. The manifest test checks every entry's labels with the
checker again. Results are not committed.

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
known noise count. These figures predate the plane path; the 2-D entries now take it,
with the same labels.

`benchmarks/clustering-dbscan-plane.toml` holds two generated 2-D Gaussian mixtures with
uniform noise that are too large for a matrix: 220,000 points, whose triangle alone would
take about 190 GB of `f64` entries, and 550,000 points. They come from the same
generator, and their known values are again regression values, the noise counts of
DBSCAN's own runs, whose labels the checker accepted. They are too large for the
debug-build manifest tests, so a release run of the manifest checks them:

```sh
just bench benchmarks/clustering-dbscan-plane.toml > target/clustering-dbscan-plane.jsonl
```

These figures were measured on the change that added the plane path, based on commit
`d93fb6b0`, on the same Apple M1 Max, shared with other work, with the manifest's
60-second time limit. Each time covers one solve. The adapter builds the R-tree
before the timer starts, so these numbers exclude index construction.

| Instance | eps | min_points | Clusters | Noise | Range queries | Seconds |
|---|---:|---:|---:|---:|---:|---:|
| `gaussian-noise-220000-2-20-6.points` | 2.0 | 10 | 39 | 24,773 | 411,911 | 2.29 |
| `gaussian-noise-550000-2-25-7.points` | 1.5 | 8 | 133 | 58,180 | 1,036,533 | 7.43 |

Both runs finished with an optimal outcome and no contradiction. On the same loaded
machine the times varied by up to a factor of two between runs.

## References

- M. Ester, H.-P. Kriegel, J. Sander and X. Xu, A density-based algorithm for
  discovering clusters in large spatial databases with noise, KDD 1996.
- scikit-learn, `sklearn.cluster.DBSCAN`,
  <https://scikit-learn.org/stable/modules/generated/sklearn.cluster.DBSCAN.html>.
