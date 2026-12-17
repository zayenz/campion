# Brute force for k-means, k-medoids and k-center

Maturity: preview. The module is `campion_clustering::brute_force`, and its id in run
records and `algorithms.toml` is `clustering.brute_force`. It is the clustering family's
oracle, so it stays at this path at any maturity level. The facade reaches it as
`campion::clustering::brute_force` with the default `clustering` feature. Python
reaches its k-means oracle as `campion.clustering.brute_force`, and C++ as
`campion::clustering::brute_force`.

## What it does

The module holds three exhaustive solvers: `brute_force::solve` for k-means,
`brute_force::solve_kmedoids` for k-medoids and `brute_force::solve_kcenter` for
k-center, which [k-medoids](#k-medoids) and [k-center](#k-center) describe.

`brute_force::solve` takes a `campion_clustering::kmeans::Instance`, n points and a
number of clusters k between 1 and n, and returns a clustering of least partition SSE,
the sum of squared Euclidean distances from each point to the mean of its cluster. It
proves the clustering optimal. Its centroids are the means of the clusters.

It takes at most `brute_force::MAX_POINTS`, 12, points; more is an error. It exists so
that the algorithms and the checker can be compared with it on small instances.

## The algorithm

It enumerates every partition of the points into exactly k non-empty clusters as a
labelling in which each point's label is at most one more than the largest before it.
So the first point has label 0, and each partition appears once, in lexicographic order
of its labels. A prefix that could no longer open the missing clusters is not extended.
Each complete labelling is scored with the partition SSE, and the first of least SSE is
kept.

There are S(n, k) partitions, the Stirling number of the second kind: at most 1,379,400
for 12 points. The run record counts the partitions examined as search nodes. Before
each one, the search stops if the time or node limit is reached, and reports the best
clustering so far as feasible, or an unknown outcome if it has none.

## Checking a result

`kmeans::Instance` implements `campion_core::SolutionChecker`. The checker confirms that
there is one label per point, each below k, and k × d centroids, and recomputes the
partition SSE from the labels and the points alone. The oracle scores partitions with
the same computation, so its cost agrees with the checker's exactly.

## The oracle

This is the oracle. Tests check it on a hand-checked instance and confirm that each
optimum uses exactly k clusters. A property test permutes the points and shows that the
optimum does not change. Lloyd's algorithm is never below its optimum on generated
instances, as [Lloyd's page](clustering-lloyd.md) describes.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kmeans crates/campion-clustering/tests/fixtures/two-pairs.points -k 2 --algorithm brute-force
```

```text
status: Optimal
cost: 1
labels: 0 0 1 1
centroids: 0 0.5; 10 10.5
```

`campion clustering kmeans --algorithm brute-force` reads the same points files as
Lloyd's algorithm, which `campion_clustering::formats` describes, and `-k` gives the
number of clusters. Lloyd's `--seed`, `--seeding` and `--max-iterations` do not apply,
and giving one exits with code 2. `--time-limit` stops the search; a search stopped
before its first partition exits with code 4.

`--json` prints the run record instead of the summary, and `--help` lists the exit codes.
A file that cannot be read, more clusters than points and more than 12 points print an
error and exit with code 1.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::kmeans::Instance;
use campion_clustering::{Points, brute_force};
use campion_core::{Limits, Outcome};

let points = Points::new(vec![0.0, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
let report = brute_force::solve(&Instance::new(points.view(), 2)?, Limits::default())?;

let Outcome::Optimal(clustering) = report.outcome else { unreachable!() };
assert_eq!(clustering.assignment().labels, [0, 0, 1, 1, 1]);
assert_eq!(clustering.cost(), 2.5);
```

## Python

`campion.clustering.brute_force` is the k-means oracle, for at most 12 points:

```python
import gecode_iris as iris
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

result = clustering.brute_force(points, 2)
print(result.labels, result.cost)
```

```text
[0 0 1 1] 1.0
```

The points are an `(n, d)` NumPy array of `float32` or `float64`, which the solver reads
in place when it is aligned and C-contiguous. It copies other layouts. Any other dtype
raises `TypeError`.
The labels are an `int64` array, the centroids a `(k, d)` array of the points' dtype, and
the cost a `float`, all exactly as in Rust and on the command line. The solve releases the
GIL, and Python has no limits and no checker. The k-medoids and k-center oracles have no Python interface.

## C++

`campion::clustering::brute_force` is the k-means oracle, for at most 12 points; more is
`ClusteringError::TooManyPoints`:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();

auto result = clustering::brute_force(points->coordinates(), points->point_count(), points->dimension(), 2)
                  .ok().value();
// result->labels() holds 0 0 1 1, and result->cost() is 1.
```

The coordinates are a span of `float` or `double`, point by point, with the point count
and the dimension; the solve reads them in place, and `float` points give `float`
centroids. `clustering::Points::read` reads a points file with the Iris spec, as `double`
coordinates. The result's `labels()` are `size_t` clusters, its `centroids()` k rows of d
coordinates, and its `cost()` the partition SSE as a `double`, all exactly as in Rust and
on the command line; the spans stay valid while the result lives. A refused input is an
error result rather than an exception, a `clustering::ClusteringError`, and a bug is
`Panic`. C++ has no limits and no checker. The k-medoids and k-center oracles have no C++
interface.

## Benchmarks

`benchmarks/clustering-brute-force.toml` holds three tiny Gaussian mixtures generated by
`campion_clustering::generators::gaussian_mixture`, with components far apart: 8 points
in 2 dimensions and 2 clusters, 10 in 2 dimensions and 3 clusters, and 12 in 3 dimensions
and 3 clusters. Each entry's options give k. The known values are optima: the partition
SSE of the generating components, which the oracle confirms. The manifest test solves
each instance again, checks the labels with the checker, recomputes each known value from
the generated points and checks that Lloyd's algorithm is never below it. Results are not
committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-brute-force.toml > target/clustering-brute-force.jsonl
```

| Instance | Points | k | SSE | Partitions | Microseconds |
|---|---:|---:|---:|---:|---:|
| `gaussian-8-2-2-1.points` | 8 | 2 | 12.226663 | 127 | 40.542 |
| `gaussian-10-2-3-1.points` | 10 | 3 | 9.900781 | 9,330 | 1,434.916 |
| `gaussian-12-3-3-1.points` | 12 | 3 | 20.094292 | 86,526 | 16,908.500 |

All three runs finished with an optimal outcome and no contradiction, and each matched its
known optimum. The partitions column counts the search nodes, the partitions into exactly
k non-empty clusters.

## k-medoids

`brute_force::solve_kmedoids` takes a `campion_clustering::kmedoids::Instance`, a
dissimilarity matrix over n objects with `i64` or `f64` costs and a number of clusters k
between 1 and n. It returns a `kmedoids::Clustering` of least cost, the sum of each
object's dissimilarity to its nearest medoid, and proves it optimal. It takes at most
`brute_force::MAX_OBJECTS`, 20, objects; more is a `TooManyObjects` error.

It enumerates every set of k medoids in lexicographic order of their increasing object
indices, labels each object with its nearest medoid, the lowest position on ties, and
keeps the first set of least cost. There are C(n, k) sets: at most 184,756 for 20
objects. The statistics count the sets examined as search nodes. Before each one, the
search stops if the time or node limit is reached, and reports the best clustering so
far as feasible, or an unknown outcome if it has none.

`kmedoids::Instance` implements `campion_core::SolutionChecker`, which confirms the
medoids and labels and recomputes the cost from the labels and the matrix alone, by the
same computation as the oracle. Tests check the oracle on a hand-checked instance, and a
property test permutes the objects and shows that the optimum does not change.
[FasterPAM](clustering-fasterpam.md) is never below its optimum on generated matrices.
It has no command or runner adapter of its own; Rust callers use it directly:

```rust
use campion_clustering::kmedoids::Instance;
use campion_clustering::{Dissimilarity, brute_force};
use campion_core::{Limits, Outcome};

// Objects at 0, 1, 10 and 12 on a line.
let entries = [0, 1, 10, 12, 1, 0, 9, 11, 10, 9, 0, 2, 12, 11, 2, 0];
let matrix = Dissimilarity::from_square(&entries, 4)?;
let report = brute_force::solve_kmedoids(&Instance::new(&matrix, 2)?, Limits::default())?;

let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
assert_eq!(clustering.assignment().medoids, [0, 2]);
assert_eq!(clustering.cost(), 3);
```

## k-center

`brute_force::solve_kcenter` takes a `campion_clustering::kcenter::Instance`, a
dissimilarity matrix over n objects and a number of clusters k between 1 and n. It
returns a `kcenter::Clustering` of least radius, the largest dissimilarity of an object
to its nearest centre, and proves it optimal. Like `solve_kmedoids`, it takes at most
20 objects, enumerates every set of k centres in lexicographic order, labels each object
with its nearest centre, the lowest position on ties, keeps the first set of least
radius, counts the sets as search nodes and honours the time and node limits.

`kcenter::Instance` implements `campion_core::SolutionChecker`, which confirms the
centres and labels and recomputes the radius from the labels and the matrix alone. A
property test permutes the objects and shows that the optimum does not change.
[Gonzalez's traversal](clustering-gonzalez.md) is within twice its optimum on generated
metric matrices, and its certified lower bound never exceeds it. It has no command or
runner adapter of its own; Rust callers use it directly:

```rust
use campion_clustering::kcenter::Instance;
use campion_clustering::{Dissimilarity, brute_force};
use campion_core::{Limits, Outcome};

// Objects at 0, 1, 10 and 12 on a line.
let entries = [0, 1, 10, 12, 1, 0, 9, 11, 10, 9, 0, 2, 12, 11, 2, 0];
let matrix = Dissimilarity::from_square(&entries, 4)?;
let report = brute_force::solve_kcenter(&Instance::new(&matrix, 2)?, Limits::default())?;

let Outcome::Optimal { solution: clustering, .. } = report.outcome else { unreachable!() };
assert_eq!(clustering.assignment().centres, [0, 2]);
assert_eq!(clustering.cost(), 2);
```

## References

- The exhaustive enumerations are written for Campion from the problem definitions.
- D. E. Knuth, The Art of Computer Programming, Volume 4A, Section 7.2.1.5, for
  restricted growth strings, the labellings that enumerate set partitions.
