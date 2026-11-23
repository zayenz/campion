# FasterPAM for k-medoids

Maturity: experimental, on its way to preview. The module is
`campion_clustering::fasterpam`, which is its final path, and its id in run records and
`algorithms.toml` is `clustering.fasterpam`. A later task records its benchmark results
and promotes it. The facade reaches it as `campion::clustering::fasterpam` with the
`clustering` feature, which is not a default feature. It has no Python or C++ interface
yet.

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
   pass cap, or when the time limit has passed before a pass.
5. Each object is labelled with its nearest medoid, the lowest position on ties.

With one cluster, there is no second-nearest medoid, and the object of least total
dissimilarity is the optimum, which one pass chooses directly.

Each pass takes O(n²) time, and each swap at most O(n·k) more. The run record counts
passes as search nodes. A stopped run still returns a clustering that the checker
accepts, and an expired limit returns the initial medoids.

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

## Benchmarks

`benchmarks/clustering-fasterpam.toml` holds Beasley's OR-Library p-median instances
pmed1 to pmed40, graphs of 100 to 900 nodes with p from 5 to 200. `campion-bench`
fetches them from OR-Library, so they are never committed, and checks each file's
sha256. The entries need no options, because each file gives p. The known values are the
optima that OR-Library lists in `pmedopt.txt`, from Beasley (1985). FasterPAM is a local
search, so a cost above an optimum is no contradiction; only a cost below one is.
Results are not committed. The task that promotes FasterPAM records its figures here. To
run them:

```sh
just bench benchmarks/clustering-fasterpam.toml > target/clustering-fasterpam.jsonl
```

## References

- E. Schubert and P. J. Rousseeuw, Fast and eager k-medoids clustering: O(k) runtime
  improvement of the PAM, CLARA, and CLARANS algorithms, Information Systems 101, 2021.
- L. Kaufman and P. J. Rousseeuw, Finding Groups in Data: An Introduction to Cluster
  Analysis, Wiley, 1990, for PAM and BUILD.
- J. E. Beasley, A note on solving large p-median problems, European Journal of
  Operational Research 21, 1985, and OR-Library,
  <https://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html>.
