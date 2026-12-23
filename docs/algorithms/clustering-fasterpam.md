# FasterPAM for k-medoids

Maturity: preview. The module is `campion_clustering::fasterpam`, and its id in run
records and `algorithms.toml` is `clustering.fasterpam`. The facade reaches it as
`campion::clustering::fasterpam` with the default `clustering` feature. Python reaches it
as `campion.clustering.kmedoids`, and C++ as
`campion::clustering::kmedoids`.

## What it does

`fasterpam::solve` takes a `campion_clustering::kmedoids::Instance`: a dissimilarity
matrix over n objects and a number of clusters k between 1 and n. It chooses k distinct
objects as medoids and labels each object with its nearest medoid. It returns a
`kmedoids::Clustering`: the medoids, as object indices counted from zero, and each
object's label, a position among the medoids in `0..k`.

The objective is the sum of each object's dissimilarity to its nearest medoid, which is
the p-median objective. FasterPAM finds a local optimum, one that no single swap of a
medoid with another object improves, so it reports the result as feasible. The matrix
is a `campion_clustering::Dissimilarity` with `i64` costs, which are exact, or `f64`
costs. An instance refuses a matrix whose largest dissimilarities sum, doubled, beyond
the cost type, so that every cost and every swap's change stays exact in `i64`.

`fasterpam::Options` holds the initialisation, its seed and the pass cap. The default is
BUILD, seed 0 and at most 100 passes, which guards against rounding in `f64` making
swaps cycle. A seed gives the same result on every platform and in every release.

## The algorithm

1. The initialisation chooses k distinct objects as the first medoids:
   - `build` (Kaufman and Rousseeuw): first the object of least total dissimilarity,
     then repeatedly the object whose addition most lowers the total dissimilarity to
     the nearest medoid, the lowest index first on ties. It ignores the seed;
   - `random`: k objects uniformly at random, without replacement.
2. Each object keeps its nearest and second-nearest medoids, and each medoid its removal
   loss: how much the cost would rise if it went and its objects moved to their
   second-nearest medoid.
3. A pass tries every object that is not a medoid, in index order. One scan of the
   objects gives the change in cost of swapping the candidate with each medoid at once:
   a shared part for objects that move to the candidate whichever medoid goes, and a part
   per medoid that starts from its removal loss (Schubert and Rousseeuw, 2021). The best
   swap, the lowest medoid position on ties, is made at once if it lowers the cost, and
   the nearest and second-nearest medoids and the removal losses are updated.
4. The search stops once every object in a row has been tried without a swap, at the
   pass cap or the node limit, whichever is fewer passes, or when the time limit has
   passed before a pass.
5. Each object is labelled with its nearest medoid, the lowest position on ties.

With one cluster, there is no second-nearest medoid, and the object of least total
dissimilarity is the optimum, which one pass chooses directly.

Each pass takes O(n²) time, and each swap at most O(n·k) more. One node is one pass, and
the run record counts passes as nodes. A stopped run still returns a clustering that the
checker accepts, and a zero node budget or an expired time limit returns the initial
medoids.

## Checking a result

`kmedoids::Instance` implements `campion_core::SolutionChecker` with the clustering as the
assignment. The checker confirms that there are k medoids, each an object and none
repeated, and one label per object, each the position of a medoid of least dissimilarity
to the object. Any nearest medoid passes, whatever the tie-breaking. It recomputes the
cost from the labels and the matrix alone, and FasterPAM reports its cost by the same
computation, so the two agree exactly.

## The oracle

`campion_clustering::brute_force::solve_kmedoids` tries every set of k medoids, for up to
20 objects; [its page](clustering-brute-force.md) describes it.

Tests run FasterPAM with both initialisations on generated matrices of 1 to 8 objects
and every k, with `i64` random dissimilarities and `f64` Euclidean distances between
uniform points. Every result passes the checker and is never below the oracle's optimum.
On larger `i64` matrices, and the same matrices as `f64`, no single swap improves an
uncapped result. A test checks BUILD's choices on a hand-computed instance.

## Command line

```sh
cargo run --release -p campion-cli -- clustering kmedoids crates/campion-clustering/tests/fixtures/repeated-edge.pmed
```

```text
status: Feasible
cost: 2
medoids: 2 0
labels: 1 0 0 0
```

`campion clustering kmedoids` reads two kinds of file:

- An OR-Library p-median file, which must have the extension `.pmed`. Its
  dissimilarities are the shortest distances in its graph, as `i64` costs, which
  `campion_clustering::formats` describes, and node 1 of the file is object 0. The file
  gives p as the number of clusters, and `-k` overrides it.
- Any other extension reads as a points file or a TEXMEX or big-ann-benchmarks vector
  file, as for [`kmeans`](clustering-lloyd.md). The dissimilarities are the `f64`
  Euclidean distances between the points, and `-k` is required.

Either may be compressed as `.gz`, `.xz` or `.zst`. `--initialisation` takes `build` or
`random`, `--seed` the seed of `random`, and `--max-iterations` the pass cap, each with
the default above. `--time-limit` stops the run before a pass once that many seconds
have passed. The `medoids` line gives the medoids and the `labels` line each object's
position among them, both counted from zero.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. The record's certificate holds the `medoids` and the `labels`, and its solver
configuration the clusters, or `file` for the file's p, the initialisation and the cap.
Its seed is the seed of a random initialisation, and `null` for BUILD. A file that
cannot be read and more clusters than objects print an error and exit with code 1. A
points file without `-k`, zero clusters, or `--seed` without `--initialisation random`
exits with code 2.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::kmedoids::{Initialisation, Instance};
use campion_clustering::{Dissimilarity, fasterpam};
use campion_core::{Limits, SolutionChecker};

// Objects at 0, 1, 10 and 12 on a line.
let entries = [0, 1, 10, 12, 1, 0, 9, 11, 10, 9, 0, 2, 12, 11, 2, 0];
let matrix = Dissimilarity::from_square(&entries, 4)?;
let instance = Instance::new(&matrix, 2)?;
let options = fasterpam::Options { initialisation: Initialisation::Random, seed: 7, ..fasterpam::Options::default() };

let report = fasterpam::solve(&instance, options, Limits::default());
let clustering = report.outcome.solution().unwrap();
assert_eq!(clustering.cost(), 3);
assert_eq!(instance.check(clustering), Ok(()));
```

## Python

`campion.clustering.kmedoids` runs FasterPAM on a matrix of dissimilarities. These are
the Euclidean distances between the points of the command-line example:

```python
import gecode_iris as iris
import numpy as np
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

distances = np.sqrt(((points[:, None, :] - points[None, :, :]) ** 2).sum(axis=2))
result = clustering.kmedoids(distances, 2)
print(result.medoids, result.labels, result.cost)
```

```text
[1 2] [0 0 1 1] 2.0
```

The keyword arguments `initialisation`, `build` or `random`, `seed` and `max_iterations`
are the options above, with the same defaults. The medoids and labels are `int64` arrays,
and the cost has the matrix's type. The dissimilarities are a square NumPy array of `int64` or `float64`, checked as
`Dissimilarity::from_square` checks them; any other dtype raises `TypeError`. Results
match Rust and the command line exactly, and the solve releases the GIL. Python has no
checker.

## C++

`campion::clustering::kmedoids` runs FasterPAM on a matrix of dissimilarities, with the
initialisation, the seed and an optional pass cap. These are the Euclidean distances
between the points of the command-line example:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();
// euclidean_distances stands for the caller's own n × n distances, summed axis by axis.
std::vector<double> distances = euclidean_distances(*points);

auto result = clustering::kmedoids(distances, points->point_count(), 2, clustering::Initialisation::Build, 0, 100)
                  .ok().value();
// result->medoids() holds 1 2, result->labels() 0 0 1 1, and result->cost() is 2.
```

The cost has the matrix's type. The entries are a span of `int64_t` or `double`, an n × n
matrix row by row, with n, checked as `Dissimilarity::from_square` checks them. Indices
and labels are `size_t` values. Results match Rust and the command line exactly. A refused
input is an error result rather than an exception, a `clustering::ClusteringError`, and a
bug is `Panic`. C++ has no checker.

## Benchmarks

`benchmarks/clustering-fasterpam.toml` holds Beasley's OR-Library p-median instances
pmed1 to pmed40, graphs of 100 to 900 nodes with p from 5 to 200. `campion-bench`
fetches them from OR-Library, so they are never committed, and checks each file's
sha256. The entries need no options, because each file gives p. The known values are the
optima that OR-Library lists in `pmedopt.txt`, from Beasley (1985). FasterPAM is a local
search, so a cost above an optimum is no contradiction; only a cost below one is.
Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-fasterpam.toml > target/clustering-fasterpam.jsonl
```

| Instance | Objects | p | Optimum | Cost | Passes | Microseconds |
|---|---:|---:|---:|---:|---:|---:|
| `pmed1.pmed` | 100 | 5 | 5,819 | 5,819 | 3 | 242.167 |
| `pmed2.pmed` | 100 | 10 | 4,093 | 4,105 | 2 | 282.375 |
| `pmed3.pmed` | 100 | 10 | 4,250 | 4,250 | 4 | 354.583 |
| `pmed4.pmed` | 100 | 20 | 3,034 | 3,046 | 2 | 455.458 |
| `pmed5.pmed` | 100 | 33 | 1,355 | 1,355 | 2 | 613.208 |
| `pmed6.pmed` | 200 | 5 | 7,824 | 7,824 | 3 | 919.167 |
| `pmed7.pmed` | 200 | 10 | 5,631 | 5,645 | 2 | 1,064.500 |
| `pmed8.pmed` | 200 | 20 | 4,445 | 4,457 | 2 | 1,741.708 |
| `pmed9.pmed` | 200 | 40 | 2,734 | 2,753 | 2 | 2,928.166 |
| `pmed10.pmed` | 200 | 67 | 1,255 | 1,263 | 3 | 4,224.042 |
| `pmed11.pmed` | 300 | 5 | 7,696 | 7,696 | 2 | 1,534.875 |
| `pmed12.pmed` | 300 | 10 | 6,634 | 6,634 | 2 | 2,495.083 |
| `pmed13.pmed` | 300 | 30 | 4,374 | 4,374 | 2 | 5,115.667 |
| `pmed14.pmed` | 300 | 60 | 2,968 | 2,974 | 3 | 9,212.250 |
| `pmed15.pmed` | 300 | 100 | 1,729 | 1,738 | 3 | 13,051.958 |
| `pmed16.pmed` | 400 | 5 | 8,162 | 8,162 | 3 | 3,082.834 |
| `pmed17.pmed` | 400 | 10 | 6,999 | 6,999 | 2 | 4,147.958 |
| `pmed18.pmed` | 400 | 40 | 4,809 | 4,811 | 2 | 11,674.375 |
| `pmed19.pmed` | 400 | 80 | 2,845 | 2,850 | 5 | 20,944.583 |
| `pmed20.pmed` | 400 | 133 | 1,789 | 1,804 | 3 | 30,228.167 |
| `pmed21.pmed` | 500 | 5 | 9,138 | 9,138 | 1 | 3,819.542 |
| `pmed22.pmed` | 500 | 10 | 8,579 | 8,669 | 2 | 6,889.916 |
| `pmed23.pmed` | 500 | 50 | 4,619 | 4,619 | 3 | 21,704.417 |
| `pmed24.pmed` | 500 | 100 | 2,961 | 2,965 | 3 | 38,250.125 |
| `pmed25.pmed` | 500 | 167 | 1,828 | 1,839 | 3 | 56,389.000 |
| `pmed26.pmed` | 600 | 5 | 9,917 | 9,924 | 2 | 6,022.709 |
| `pmed27.pmed` | 600 | 10 | 8,307 | 8,307 | 3 | 9,708.750 |
| `pmed28.pmed` | 600 | 60 | 4,498 | 4,505 | 5 | 37,543.625 |
| `pmed29.pmed` | 600 | 120 | 3,033 | 3,039 | 4 | 65,211.667 |
| `pmed30.pmed` | 600 | 200 | 1,989 | 2,010 | 2 | 95,909.000 |
| `pmed31.pmed` | 700 | 5 | 10,086 | 10,086 | 1 | 7,610.833 |
| `pmed32.pmed` | 700 | 10 | 9,297 | 9,297 | 2 | 13,219.708 |
| `pmed33.pmed` | 700 | 70 | 4,700 | 4,705 | 3 | 57,053.291 |
| `pmed34.pmed` | 700 | 140 | 3,013 | 3,027 | 3 | 101,566.375 |
| `pmed35.pmed` | 800 | 5 | 10,400 | 10,400 | 2 | 9,950.500 |
| `pmed36.pmed` | 800 | 10 | 9,934 | 9,934 | 2 | 16,506.750 |
| `pmed37.pmed` | 800 | 80 | 5,057 | 5,064 | 3 | 84,141.250 |
| `pmed38.pmed` | 900 | 5 | 11,060 | 11,060 | 3 | 17,264.542 |
| `pmed39.pmed` | 900 | 10 | 9,423 | 9,423 | 2 | 18,967.666 |
| `pmed40.pmed` | 900 | 90 | 5,128 | 5,142 | 4 | 120,891.292 |

All forty runs finished with a feasible outcome and no contradiction. FasterPAM reaches the
optimum on 18 instances, and its cost is on average 0.21% and at most 1.06% above the
optimum, on pmed22.

## References

- E. Schubert and P. J. Rousseeuw, Fast and eager k-medoids clustering: O(k) runtime
  improvement of the PAM, CLARA, and CLARANS algorithms, Information Systems 101, 2021.
- L. Kaufman and P. J. Rousseeuw, Finding Groups in Data: An Introduction to Cluster
  Analysis, Wiley, 1990, for PAM and BUILD.
- J. E. Beasley, A note on solving large p-median problems, European Journal of
  Operational Research 21, 1985, and OR-Library,
  <https://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html>.
