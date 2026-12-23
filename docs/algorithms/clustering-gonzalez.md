# Gonzalez's k-center

Maturity: preview. The module is `campion_clustering::gonzalez`, and its id in run
records and `algorithms.toml` is `clustering.gonzalez`. The facade reaches it as
`campion::clustering::gonzalez` with the default `clustering` feature. Python reaches it
as `campion.clustering.kcenter`, and C++ as
`campion::clustering::kcenter`.

## What it does

`gonzalez::solve` takes a `campion_clustering::kcenter::Instance`: a dissimilarity
matrix over n objects and a number of clusters k between 1 and n. It chooses k distinct
objects as centres and labels each object with its nearest centre. It returns a
`kcenter::Clustering`: the centres, as object indices counted from zero, and each
object's label, a position among the centres in `0..k`.

The objective is the radius: the largest dissimilarity of an object to its nearest
centre. The traversal does not prove its radius optimal, so it reports the result as
feasible. On a matrix known to be a metric, it also reports a lower bound on the optimal
radius with its certificate, a `kcenter::Separation`, and its radius is then at most
twice the optimum. The matrix is a `campion_clustering::Dissimilarity` with `i64` or
`f64` costs.

`gonzalez::Options` holds the start: `Start::Object(i)`, object i, which is the default
for i = 0, or `Start::Random { seed }`, an object drawn from the seed. A seed gives the
same result on every platform and in every release. A start object that is not an
object's index is a `StartOutOfRange` error.

## The algorithm

1. The start object is the first centre.
2. Each object keeps its dissimilarity to its nearest centre and that centre's position.
3. While there are fewer than k centres, the object farthest from its nearest centre,
   among those that are not centres, the lowest index first on ties, becomes the next
   centre (Gonzalez, 1985). Each object nearer to it than to its centre so far is
   relabelled, so each object's label is its nearest centre, the lowest position on
   ties.
4. The radius is the largest dissimilarity of an object to its centre.

It takes O(n·k) time. The run record counts the centres as search nodes. It runs to the
end, because fewer than k centres would not be a solution: a time limit does not stop
it, and the runner refuses a node limit.

## The lower bound

The object that the traversal would choose next, the (k+1)-th, is at distance r, the
radius, from every centre. Each centre was the farthest object when it was chosen, and no
object's distance to its nearest centre grows, so each centre is at least r from the
centres before it. The k + 1 objects are therefore pairwise at least r apart. Any k
centres leave two of them in one cluster, and in a metric the triangle inequality puts
one of the two at least r/2 from their centre. So the optimum is at least r/2, and for
`i64` costs at least ⌈r/2⌉, while the radius is r.

The bound needs the triangle inequality, so only a matrix whose `is_metric` is true gets
one. A matrix built from points with unrounded Euclidean distances, or read from a
p-median file as shortest distances, is a metric. Squared Euclidean distances, Euclidean
distances rounded to integers and a caller's matrix are not, unless the caller declares
the matrix metric. For example, the matrix with d(0, 1) = 1, d(1, 2) = 1 and
d(0, 2) = 100 gets no bound, and neither do the points 0, 1.4 and 2.8 with rounded
distances 1, 1 and 3. With k = n the radius is 0 and no object is left to separate, so
there is no bound either.

## Checking a result

`kcenter::Instance` implements `campion_core::SolutionChecker` with the clustering as the
assignment. The checker confirms that there are k centres, each an object and none
repeated, and one label per object, each the position of a centre of least dissimilarity
to the object. Any nearest centre passes, whatever the tie-breaking. It recomputes the
radius from the labels and the matrix alone.

`kcenter::Instance::check_bound` checks a bound and its separation apart from the solver:
the matrix must be known to be a metric, the separation must hold k + 1 distinct objects,
each pair at least its distance apart in the matrix, and the bound must not exceed half
that distance, rounded up for `i64`.

## The oracle

`campion_clustering::brute_force::solve_kcenter` tries every set of k centres, for up to
20 objects; [its page](clustering-brute-force.md#k-center) describes it.

Tests run the traversal from several starts on generated metric matrices of 1 to 8
objects and every k: the shortest paths of random `i64` matrices, and `f64` Euclidean
distances between uniform points. Every clustering passes the checker, every radius is
at most twice the oracle's optimum, and every bound passes the bound checker and never
exceeds the optimum. Tests also check the traversal's choices on a hand-computed
instance, the matrices above that get no bound, and the start.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kcenter crates/campion-clustering/tests/fixtures/repeated-edge.pmed
```

```text
status: Feasible
cost: 2
centres: 0 3
labels: 0 1 1 1
lower bound: 1
```

`campion clustering kcenter` reads the same files as
[`kmedoids`](clustering-fasterpam.md): an OR-Library p-median file with the extension
`.pmed`, whose p gives the number of clusters unless `-k` overrides it, or a points or
vector file, whose dissimilarities are the `f64` Euclidean distances between the points
and which needs `-k`. `--start` gives the first centre's object index, by default 0, and
`--seed` draws it at random instead; the two exclude each other. The `centres` line gives
the centres and the `labels` line each object's position among them, both counted from
zero. The `lower bound` line appears when the matrix is a metric and k is below n.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. The record's certificate holds the `centres` and the `labels`, its solver
configuration the clusters, or `file` for the file's p, and the `start`, an object index
or `random`. Its seed is the seed of a random start, and `null` otherwise. Its `bound` is
the lower bound and its `witness` the separation: the `objects` and their `distance`. A
file that cannot be read, more clusters than objects and a start object out of range
print an error and exit with code 1. A points file without `-k`, zero clusters, or both
`--start` and `--seed` exits with code 2.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::kcenter::Instance;
use campion_clustering::{Dissimilarity, gonzalez};
use campion_core::{Outcome, SolutionChecker};

// Objects at 0, 1, 10 and 12 on a line, which is a metric.
let entries = [0, 1, 10, 12, 1, 0, 9, 11, 10, 9, 0, 2, 12, 11, 2, 0];
let matrix = Dissimilarity::from_square(&entries, 4)?.declare_metric();
let instance = Instance::new(&matrix, 2)?;

let report = gonzalez::solve(&instance, gonzalez::Options::default())?;
let Outcome::Feasible { solution, bound: Some(bound) } = report.outcome else { unreachable!() };
assert_eq!(solution.cost(), 2);
assert_eq!(instance.check(&solution), Ok(()));
assert_eq!(bound.value, 1);
assert_eq!(instance.check_bound(&bound), Ok(()));
```

## Python

`campion.clustering.kcenter` runs the traversal on a matrix of dissimilarities. These are
the Euclidean distances between the points of the command-line example, which form a
metric:

```python
import gecode_iris as iris
import numpy as np
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

distances = np.sqrt(((points[:, None, :] - points[None, :, :]) ** 2).sum(axis=2))
result = clustering.kcenter(distances, 2, start=3, metric=True)
print(result.centres, result.labels, result.radius, result.lower_bound)
```

```text
[3 0] [1 1 0 0] 1.0 0.5
```

`start` and `seed` choose the first centre as `--start` and `--seed` do. A caller's matrix
is not known to be a metric, so `metric=True` declares it one, unchecked, as
`Dissimilarity::declare_metric` does; without it, `lower_bound` is `None`. The radius and
bound have the matrix's type. The dissimilarities are a square NumPy array of `int64` or `float64`, checked as
`Dissimilarity::from_square` checks them; any other dtype raises `TypeError`. Results
match Rust and the command line exactly, and the solve releases the GIL. Python has no
checker.

## C++

`campion::clustering::kcenter` runs the traversal from a start object, and
`kcenter_random` from an object drawn from a seed. The last argument declares the matrix a
metric, unchecked, as `Dissimilarity::declare_metric` does; without it, `lower_bound()` is
`std::nullopt`. These are the Euclidean distances between the points of the command-line
example:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();
// euclidean_distances stands for the caller's own n × n distances, summed axis by axis.
std::vector<double> distances = euclidean_distances(*points);

auto result = clustering::kcenter(distances, points->point_count(), 2, 3, true).ok().value();
// result->centres() holds 3 0, result->labels() 1 1 0 0, result->radius() is 1,
// and result->lower_bound() is 0.5.
```

The radius and bound have the matrix's type. The entries are a span of `int64_t` or
`double`, an n × n matrix row by row, with n, checked as `Dissimilarity::from_square`
checks them. Indices and labels are `size_t` values. Results match Rust and the command
line exactly. A refused input is an error result rather than an exception, a
`clustering::ClusteringError`, and a bug is `Panic`. C++ has no checker.

## Benchmarks

`benchmarks/clustering-gonzalez.toml` holds Beasley's OR-Library p-median instances
pmed1 to pmed40, graphs of 100 to 900 nodes with p from 5 to 200, and six generated
matrices of 8 to 20 objects. `campion-bench` fetches the pmed files from OR-Library, so
they are never committed, and checks each file's sha256. The generated entries come from
`campion_clustering::generators::random_dissimilarity`, written as p-median files of the
complete graph whose edge weights are the matrix's entries, so their shortest distances
are a metric. No entry needs options.

Published p-center optima for the pmed instances are unverified, so their known values
are regression values: the traversal's own radii, from runs whose clustering the
checker accepted. The generated entries' known values are the oracle's optima, and the
manifest test confirms each, checks the clustering and the separation's bound with the
checkers, and checks that the radius is at most twice the optimum. Results are not
committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-gonzalez.toml > target/clustering-gonzalez.jsonl
```

| Instance | Objects | k | Radius | Lower bound | Optimum | Microseconds |
|---|---:|---:|---:|---:|---:|---:|
| `pmed1.pmed` | 100 | 5 | 186 | 93 | — | 4.959 |
| `pmed2.pmed` | 100 | 10 | 131 | 66 | — | 8.167 |
| `pmed3.pmed` | 100 | 10 | 154 | 77 | — | 7.417 |
| `pmed4.pmed` | 100 | 20 | 114 | 57 | — | 14.417 |
| `pmed5.pmed` | 100 | 33 | 71 | 36 | — | 19.125 |
| `pmed6.pmed` | 200 | 5 | 138 | 69 | — | 9.750 |
| `pmed7.pmed` | 200 | 10 | 96 | 48 | — | 28.334 |
| `pmed8.pmed` | 200 | 20 | 82 | 41 | — | 26.917 |
| `pmed9.pmed` | 200 | 40 | 57 | 29 | — | 48.750 |
| `pmed10.pmed` | 200 | 67 | 31 | 16 | — | 64.541 |
| `pmed11.pmed` | 300 | 5 | 73 | 37 | — | 12.750 |
| `pmed12.pmed` | 300 | 10 | 71 | 36 | — | 18.750 |
| `pmed13.pmed` | 300 | 30 | 59 | 30 | — | 51.416 |
| `pmed14.pmed` | 300 | 60 | 40 | 20 | — | 94.416 |
| `pmed15.pmed` | 300 | 100 | 25 | 13 | — | 136.042 |
| `pmed16.pmed` | 400 | 5 | 84 | 42 | — | 14.958 |
| `pmed17.pmed` | 400 | 10 | 56 | 28 | — | 22.541 |
| `pmed18.pmed` | 400 | 40 | 44 | 22 | — | 92.166 |
| `pmed19.pmed` | 400 | 80 | 28 | 14 | — | 147.458 |
| `pmed20.pmed` | 400 | 133 | 19 | 10 | — | 245.167 |
| `pmed21.pmed` | 500 | 5 | 53 | 27 | — | 20.417 |
| `pmed22.pmed` | 500 | 10 | 56 | 28 | — | 37.667 |
| `pmed23.pmed` | 500 | 50 | 34 | 17 | — | 129.042 |
| `pmed24.pmed` | 500 | 100 | 23 | 12 | — | 247.583 |
| `pmed25.pmed` | 500 | 167 | 15 | 8 | — | 391.750 |
| `pmed26.pmed` | 600 | 5 | 50 | 25 | — | 21.250 |
| `pmed27.pmed` | 600 | 10 | 43 | 22 | — | 40.417 |
| `pmed28.pmed` | 600 | 60 | 28 | 14 | — | 188.417 |
| `pmed29.pmed` | 600 | 120 | 19 | 10 | — | 350.125 |
| `pmed30.pmed` | 600 | 200 | 14 | 7 | — | 529.708 |
| `pmed31.pmed` | 700 | 5 | 42 | 21 | — | 27.833 |
| `pmed32.pmed` | 700 | 10 | 45 | 23 | — | 59.000 |
| `pmed33.pmed` | 700 | 70 | 25 | 13 | — | 262.834 |
| `pmed34.pmed` | 700 | 140 | 17 | 9 | — | 492.917 |
| `pmed35.pmed` | 800 | 5 | 38 | 19 | — | 26.500 |
| `pmed36.pmed` | 800 | 10 | 41 | 21 | — | 51.667 |
| `pmed37.pmed` | 800 | 80 | 25 | 13 | — | 327.541 |
| `pmed38.pmed` | 900 | 5 | 39 | 20 | — | 25.000 |
| `pmed39.pmed` | 900 | 10 | 35 | 18 | — | 57.000 |
| `pmed40.pmed` | 900 | 90 | 21 | 11 | — | 447.708 |
| `random-8-2-1.pmed` | 8 | 2 | 29 | 15 | 15 | 0.750 |
| `random-10-3-2.pmed` | 10 | 3 | 9 | 5 | 8 | 0.667 |
| `random-12-3-3.pmed` | 12 | 3 | 43 | 22 | 35 | 0.709 |
| `random-14-4-4.pmed` | 14 | 4 | 14 | 7 | 11 | 0.958 |
| `random-16-4-5.pmed` | 16 | 4 | 25 | 13 | 19 | 0.917 |
| `random-20-5-6.pmed` | 20 | 5 | 11 | 6 | 10 | 1.375 |

All 46 runs finished with a feasible outcome and no contradiction. The k column counts the
search nodes, the centres chosen. On each pmed instance the radius matches its regression
value and the certified lower bound is half the radius, rounded up. On the generated
matrices the radius is within twice the optimum, and the lower bound never exceeds it.

## References

- T. F. Gonzalez, Clustering to minimize the maximum intercluster distance, Theoretical
  Computer Science 38, 1985.
- J. E. Beasley, A note on solving large p-median problems, European Journal of
  Operational Research 21, 1985, and OR-Library,
  <https://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html>.
