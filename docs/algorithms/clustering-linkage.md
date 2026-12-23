# Hierarchical linkage

Maturity: preview. The module is `campion_clustering::linkage`, and its id in run
records and `algorithms.toml` is `clustering.linkage`. The facade reaches it as
`campion::clustering::linkage` with the default `clustering` feature. Python reaches it
as `campion.clustering.linkage`, and C++ as
`campion::clustering::linkage`.

## What it does

`linkage::solve` takes a `linkage::Instance`: a `campion_clustering::Dissimilarity`
matrix over n objects and a `linkage::Method`. Starting from one cluster per object, it
merges a closest pair of current clusters until one cluster holds every object, and
returns a `linkage::Dendrogram` of the n − 1 merges. The method gives the linkage, the
distance between clusters A and B:

- `single`: the least dissimilarity between an object of A and one of B;
- `complete`: the largest such dissimilarity;
- `average`: the mean over the |A|·|B| pairs;
- `ward`: sqrt(2·ΔSSE), where ΔSSE is the rise in the sum of squared distances to the
  cluster means that merging A and B causes.

Single and complete linkage take `i64` or `f64` dissimilarities, through
`Instance::single` and `Instance::complete`, because their heights are matrix entries.
Average and Ward linkage divide, so they take `f64`, through `Instance::new`. Ward needs
a matrix of squared Euclidean distances: one that `Dissimilarity::from_points` builds
with `Distance::SquaredEuclidean`, or one the caller marks with
`declare_squared_euclidean`, which is not checked. Any other matrix gives
`InstanceError::NotSquaredEuclidean`. The instance also requires (n − 1) times the
largest entry, and for average and Ward n² times it, to be finite in the cost type, or
it gives `InstanceError::CostOutOfRange`.

### Ward's heights

Ward works on squared distances and reports the height sqrt(2·ΔSSE), on the scale of the
distances, as `scipy.cluster.hierarchy.linkage(points, method="ward")` does. For two
points this is their Euclidean distance: the points 0 and 2 merge at height 2, from the
squared distance 4.

### The dendrogram

The dendrogram follows SciPy's linkage-matrix convention, so its merges compare row for
row with SciPy's. Objects are clusters 0 to n − 1, and merge i forms cluster n + i. Each
`Merge` holds its two children, the smaller id `first`, its `height` and the `size` of
the cluster it forms. The merges are in order of height; merges of equal height keep the
order in which the algorithm found them.

`Dendrogram::cut(k)` applies the first n − k merges and returns each object's cluster,
numbered from zero in the order of each cluster's first object. k = n gives each object
its own cluster and k = 1 one cluster for all. k = 0 and k > n give a `CutError`.

### Cost, ties and status

The cost is the sum of the merge heights. Every valid single-linkage dendrogram has the
weights of a minimum spanning tree as its heights, so its cost is fixed, and `solve`
reports single linkage as optimal. For the other methods a tie between closest pairs can
change later heights: complete linkage on the points 0, 1, 2 and 3.5 has height sums 6
or 6.5, depending on which of the pairs at distance 1 merges first. So `solve` reports
complete, average and Ward dendrograms as feasible, with no bound. The runner adapter
declares the height sum a summary for every method, so its run record shows every
dendrogram as feasible, without a bound.

## The algorithm

- **Single linkage** follows Prim's algorithm on the dense matrix, growing a minimum
  spanning tree from object 0 and adding the lowest object on ties. Its edges, sorted by
  weight, are the merges. It takes O(n²) time and O(n) extra space.
- **Complete, average and Ward linkage** follow the nearest-neighbour chain algorithm
  (Müllner, 2011) on a copy of the matrix. The chain repeatedly appends the nearest
  neighbour of its last cluster, keeping the previous cluster on a tie so that the chain
  ends, until its last two clusters are each other's nearest neighbours; those merge.
  The Lance-Williams formulas update the linkages to the merged cluster: the larger of
  the two for complete, the size-weighted mean for average, and for Ward
  ((|A| + |C|)·w(A, C) + (|B| + |C|)·w(B, C) − |C|·w(A, B))/(|A| + |B| + |C|) on the
  squared linkages w = 2·ΔSSE. It takes O(n²) time and O(n²) space.

The chain finds merges out of order, so they are sorted stably by height, as SciPy does
with a merge sort, and a union-find over the objects renumbers their children to the
clusters of the convention and counts their sizes. Ward's heights are square roots of
the squared linkages, which keeps their order. The run record counts the merges as
search nodes. It runs to the end: a time limit does not stop it, and the runner refuses
a node limit.

## Checking a result

`linkage::Instance` implements `campion_core::SolutionChecker` with the dendrogram as the
assignment. The checker replays the merges and recomputes each linkage from the matrix
alone, never from the Lance-Williams formulas: from the least, the largest or the sum of
the dissimilarities between two clusters' objects, and for Ward also the sums within
each cluster, from which 2·ΔSSE follows. It confirms that:

- there are n − 1 merges;
- each merge joins two current clusters: objects, or clusters that an earlier merge
  formed and no later merge has joined yet;
- each merge's size is the sum of its children's;
- each merge's height is its children's linkage;
- no other pair of current clusters has a smaller linkage.

It accepts either child order and any choice among tied pairs, and returns the sum of
the heights. Single and complete heights are matrix entries, so they must match exactly.
Average and Ward heights come from the Lance-Williams formulas in `f64`, so they must
match within a relative tolerance of 1e-9 of the magnitude of the terms that the
recomputation sums, and another pair counts as closer only beyond that tolerance. The
checker takes O(n³) time and O(n²) space, which suits instances of some hundreds of
objects.

Tests check hand-computed dendrograms: Ward on the points 0 and 2 and on their declared
squared-distance matrix, and all four methods on the points 0, 1, 10 and 10.5, whose
merges the chain finds out of order. They check that single-linkage heights equal the
sorted weights of `campion_graph`'s minimum spanning forest, that the checker accepts
both choices among tied pairs, and that it rejects a merge of a pair that is not
closest, a wrong height, an invalid or reused child, a wrong size, a wrong number of
merges and a wrong cost. On generated Gaussian mixtures the checker accepts the
dendrograms of all four methods, and on random `i64` matrices with many ties those of
single and complete linkage, and of average linkage on the same entries as `f64`. Cuts
are checked for every k on a fixture.

## Command line

```sh
cargo run --release -p campion-cli -- clustering linkage crates/campion-clustering/tests/fixtures/two-pairs.points --method ward -k 2
```

```text
status: Feasible
summary: 22
merges: 0 1 1 2; 2 3 1 2; 4 5 20 4
labels: 0 0 1 1
```

`campion clustering linkage` reads a points or vector file, whose dissimilarities are the
`f64` Euclidean distances between the points, squared for Ward. It refuses p-median
files. `--method` is required and takes `single`, `complete`, `average` or `ward`. `-k`
or `--clusters` cuts the dendrogram into that many flat clusters. The `merges` line gives
each merge's children, height and size, separated by semicolons, and the `labels` line,
with `-k`, each point's cluster in the cut.

`--json` prints the run record instead of the summary, and `--help` lists the exit
codes. The record's certificate holds the `dendrogram`, with its `merges` as objects of
`first`, `second`, `height` and `size`, and the `labels` of the cut, or `null` without
`-k`. Its cost is the sum of the heights, and its solver configuration holds the
`method` and the `clusters`, or `none`. A file that cannot be read, or a `-k` above the
number of points, prints an error and exits with code 1. A missing or unknown method, or
a `-k` of zero, exits with code 2.

## Rust

The crate is not published yet, so depend on it by path, or on the facade with the
`clustering` feature.

```rust
use campion_clustering::linkage::{self, Instance, Merge};
use campion_clustering::Dissimilarity;
use campion_core::SolutionChecker;

// Objects at 0, 1 and 10 on a line.
let entries = [0, 1, 10, 1, 0, 9, 10, 9, 0];
let matrix = Dissimilarity::from_square(&entries, 3)?;
let instance = Instance::single(&matrix)?;

let report = linkage::solve(&instance);
let dendrogram = report.outcome.solution().unwrap();
assert_eq!(
    dendrogram.assignment().merges,
    [
        Merge { first: 0, second: 1, height: 1, size: 2 },
        Merge { first: 2, second: 3, height: 9, size: 3 },
    ]
);
assert_eq!(dendrogram.cost(), 10);
assert_eq!(instance.check(dendrogram), Ok(()));
assert_eq!(dendrogram.assignment().cut(2), Ok(vec![0, 0, 1]));
```

## Python

`campion.clustering.linkage` returns the dendrogram as a SciPy linkage matrix, an
`(n - 1, 4)` `float64` array whose rows are the merges: the two children, the height and
the size. Ward linkage takes the entries as squared Euclidean distances, unchecked, as
`Dissimilarity::declare_squared_euclidean` does:

```python
import gecode_iris as iris
import numpy as np
from campion import clustering

spec = iris.Spec.load("crates/campion-clustering/formats/points.iris")
points = spec.read("crates/campion-clustering/tests/fixtures/two-pairs.points").array("coordinates")

squared = ((points[:, None, :] - points[None, :, :]) ** 2).sum(axis=2)
print(clustering.linkage(squared, "ward").tolist())
```

```text
[[0.0, 1.0, 1.0, 2.0], [2.0, 3.0, 1.0, 2.0], [4.0, 5.0, 20.0, 4.0]]
```

An `int64` matrix takes single and complete linkage, and average or Ward linkage on one
raises `TypeError`. SciPy's `scipy.cluster.hierarchy.fcluster` cuts the matrix into flat
clusters. The dissimilarities are a square NumPy array of `int64` or `float64`, checked as
`Dissimilarity::from_square` checks them; any other dtype raises `TypeError`. Results
match Rust and the command line exactly, and the solve releases the GIL. Python has no
checker.

## C++

`campion::clustering::linkage` returns the dendrogram's merges in SciPy's convention, one
entry per merge in `firsts()`, `seconds()`, `heights()` and `sizes()`, the heights in the
matrix's type. Ward linkage takes the entries as squared Euclidean distances, unchecked,
as `Dissimilarity::declare_squared_euclidean` does:

```cpp
#include <campion/clustering/Points.hpp>
#include <campion/clustering/free_functions.hpp>

namespace clustering = campion::clustering;

// read_file stands for the caller's own helper that returns the bytes of a file.
const std::vector<uint8_t> bytes = read_file("crates/campion-clustering/tests/fixtures/two-pairs.points");
auto points = clustering::Points::read(bytes).ok().value();

// squared_euclidean_distances stands for the caller's own n × n matrix, summed axis by axis.
std::vector<double> squared = squared_euclidean_distances(*points);
auto dendrogram = clustering::linkage(squared, points->point_count(), clustering::LinkageMethod::Ward)
                      .ok().value();
// firsts() holds 0 2 4, seconds() 1 3 5, heights() 1 1 20, and sizes() 2 2 4.
```

An `int64_t` matrix takes single and complete linkage, and average or Ward linkage on one
is `ClusteringError::MethodNeedsFloat64`. The entries are a span of `int64_t` or `double`,
an n × n matrix row by row, with n, checked as `Dissimilarity::from_square` checks them.
Indices and labels are `size_t` values. Results match Rust and the command line exactly. A
refused input is an error result rather than an exception, a
`clustering::ClusteringError`, and a bug is `Panic`. C++ has no checker.

## Benchmarks

`benchmarks/clustering-linkage.toml` holds five generated Gaussian mixtures of 200 to 500
points in two to four dimensions, from `campion_clustering::generators::gaussian_mixture`:
one for single, complete and average linkage and two for Ward. Each entry's options give
the method and, for some, the k of a cut, for example `options = { method = "ward", k = 5
}`. The known values are regression values, the height sums of the solver's own runs,
whose dendrograms the checker accepted, and they agree with
`scipy.cluster.hierarchy.linkage` on the same points to within 1e-15 relative. The
single-linkage height sum is fixed, and ties can change the others. The manifest test
checks every entry's dendrogram with the checker again and its labels against the cut.
Results are not committed.

These figures were measured at commit `ef26b6a0` on an Apple M1 Max with 10 logical cores
and 64 GiB of memory, running macOS, with the manifest's 60-second time limit. The time is
that of the solve alone, from one run of each instance. To reproduce them, run this from a
clean checkout:

```sh
just bench benchmarks/clustering-linkage.toml > target/clustering-linkage.jsonl
```

| Instance | Method | Cut k | Height sum | Merges | Microseconds |
|---|---|---:|---:|---:|---:|
| `gaussian-300-2-4-1.points` | single | 4 | 374.934623 | 299 | 455.333 |
| `gaussian-400-3-5-2.points` | complete | — | 2,368.171221 | 399 | 1,312.083 |
| `gaussian-500-2-6-3.points` | average | 6 | 1,208.205916 | 499 | 1,928.833 |
| `gaussian-500-4-5-4.points` | ward | 5 | 9,067.251897 | 499 | 2,000.459 |
| `gaussian-200-2-3-5.points` | ward | — | 1,158.296510 | 199 | 363.042 |

All five runs finished with no contradiction, and each height sum matched its known value:
the single-linkage run as an optimal outcome and the others as feasible ones. The merges
column counts the search nodes, n − 1 for n points.

## References

- D. Müllner, Modern hierarchical, agglomerative clustering algorithms,
  arXiv:1109.2378, 2011, <https://arxiv.org/abs/1109.2378>.
- SciPy, `scipy.cluster.hierarchy.linkage`,
  <https://docs.scipy.org/doc/scipy/reference/generated/scipy.cluster.hierarchy.linkage.html>.
