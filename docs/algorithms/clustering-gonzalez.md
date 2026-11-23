# Gonzalez's k-center

Maturity: experimental, on its way to preview. The module is
`campion_clustering::gonzalez`, which is its final path, and its id in run records and
`algorithms.toml` is `clustering.gonzalez`. A later task records its benchmark results
and promotes it. The facade reaches it as `campion::clustering::gonzalez` with the
`clustering` feature, which is not a default feature. It has no Python or C++ interface
yet.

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
end whatever the limits, because fewer than k centres would not be a solution.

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

## Benchmarks

`benchmarks/clustering-gonzalez.toml` holds Beasley's OR-Library p-median instances
pmed1 to pmed40, graphs of 100 to 900 nodes with p from 5 to 200, and six generated
matrices of 8 to 20 objects. `campion-bench` fetches the pmed files from OR-Library, so
they are never committed, and checks each file's sha256. The generated entries come from
`campion_clustering::generators::random_dissimilarity`, written as p-median files of the
complete graph whose edge weights are the matrix's entries, so their shortest distances
are a metric. No entry needs options.

Published p-center optima for the pmed instances are unverified, so their known values
are best bounds: the traversal's own radii, from runs whose clustering the checker
accepted. The generated entries' known values are the oracle's optima, and the manifest
test confirms each, checks the clustering and the separation's bound with the checkers,
and checks that the radius is at most twice the optimum. Results are not committed. The
task that promotes the traversal records its figures here. To run them:

```sh
just bench benchmarks/clustering-gonzalez.toml > target/clustering-gonzalez.jsonl
```

## References

- T. F. Gonzalez, Clustering to minimize the maximum intercluster distance, Theoretical
  Computer Science 38, 1985.
- J. E. Beasley, A note on solving large p-median problems, European Journal of
  Operational Research 21, 1985, and OR-Library,
  <https://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html>.
