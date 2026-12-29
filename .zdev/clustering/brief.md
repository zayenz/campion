# Clustering

This brief records the plan discussed with the user on 2026-11-12. It is the
authoritative synthesis for the area. Follow
[docs/architecture.md](../../docs/architecture.md) for the family rules
(oracle, checker, generators, runner adapter, command, manifests, maturity
gates).

## Objective

Add `campion-clustering`, a family crate for partitioning points or objects
into clusters. It covers k-means, k-medoids, k-center, DBSCAN and hierarchical
linkage, and the recent e-means mini-batch method.

Observable success:

- From Rust, a caller clusters a point set with k-means: random, k-means++ or
  greedy k-means++ seeding, then Lloyd, Hamerly, Sculley mini-batch or
  e-means. Points may be `f32` or `f64`. Results are deterministic for a seed.
- One-dimensional k-means is solved to optimality by dynamic programming.
- From a dissimilarity matrix, a caller gets k-medoids by FasterPAM,
  k-center by Gonzalez's farthest-first traversal with its lower bound,
  DBSCAN clusters and noise, and single, complete, average or Ward linkage
  dendrograms.
- Every result passes an independent checker, and the exact solvers agree
  with a brute-force oracle on small instances.
- With the `parallel` feature, the k-means assignment step runs on rayon and
  gives bit-identical results to the serial build.
- The classic algorithms reach preview: a command, manifests with recorded
  results, documentation pages and bindings. e-means is at preview
  too, for the regime measured in `clustering-011`, without bindings so far.

## Boundaries and non-goals

- Algorithms in scope (user decision, 2026-11-12): the k-means core,
  k-medoids, k-center, DBSCAN and hierarchical linkage.
- No GPU code, low-precision (BF16, FP8, INT8) assignment, approximate (IVF)
  assignment, distributed or sharded training. Those are what make e-means
  fast at 10^9 points; Campion implements the algorithm, not that system.
- No spatial index of this crate's own (k-d tree, ball tree, grid). The
  dissimilarity-based algorithms work on an explicit n×n matrix, so they are
  for up to tens of thousands of objects. DBSCAN on 2-D points instead uses
  the R-tree of the shared `campion-geometry` crate (user decision,
  2026-11-30; `clustering-022`).
- No exact k-means beyond one dimension (column generation, branch and bound).
- No HDBSCAN, OPTICS, spectral or Gaussian-mixture clustering.
- No kernel or spherical k-means, and no weighted points, in the first version.
- No partition-comparison metrics beyond ARI and NMI (see "Agreement
  metrics").

## Terms and settled decisions

- **Two models.**
  - `Points<T>`: n points in d dimensions, row-major, with `T` either `f32` or
    `f64` through a sealed coordinate trait (user decision, 2026-11-12). The
    builder rejects NaN and infinite coordinates, n = 0 and d = 0.
  - `Dissimilarity<C: Cost>`: a symmetric n×n matrix with a zero diagonal,
    stored as its upper triangle. `C` is `i64` (exact, the primary choice) or
    `f64`. `Points` builds one with Euclidean or squared Euclidean distance.
  k-means works on `Points`; k-medoids, k-center, DBSCAN and linkage work on
  `Dissimilarity`. Ward linkage needs squared Euclidean distances, so it takes
  `Points` or a matrix that the caller declares squared Euclidean.
- **Arithmetic for k-means.** Coordinates, centroids and distance kernels use
  `T`. Cluster sums and every reported objective accumulate in `f64`, so an
  `f32` run on a million points does not lose its centroids to rounding. The
  reported and recorded cost is the partition SSE as `f64`: the sum of squared
  distances from each point to the mean of its cluster, recomputed from the
  labels. The mean squared error is SSE/n. A result also carries the
  algorithm's own trained centroids, which for mini-batch and e-means are not
  the cluster means; wherever both appear, they are named apart. The
  nearest-final-centroid SSE (each point to its nearest trained centroid) is a
  different quantity, used only when comparing with other implementations.
- **Labels for stochastic methods.** Mini-batch and e-means finish with one full
  assignment pass of every point to the final centroids, so that every object
  has a label even for a fractional epoch budget or an interrupted run. That
  pass is reported apart from the training epochs.
- **Clusterings.** A flat clustering is a label per object in `0..k`, plus
  noise for DBSCAN. A k-means result also carries its centroids; a k-medoids or
  k-center result carries its medoid or centre indices. A dendrogram is n − 1
  merges `(a, b, height, size)` in SciPy's linkage-matrix convention, so it
  compares directly with `scipy.cluster.hierarchy.linkage`; it can be cut into
  k flat clusters.
- **Checkers.** Each objective has an independent checker through the core
  checking trait. It recomputes the cost from the labels and the data, not from
  the solver's state:
  - k-means SSE from labels, with centroids recomputed as cluster means;
  - k-medoids: the sum of each object's dissimilarity to its nearest medoid;
  - k-center: the largest dissimilarity to the nearest centre;
  - DBSCAN: core points have at least `min_points` objects (themselves
    included) within `eps`; clusters are the connected components of core
    points under the `eps` relation; each border point is in the cluster of
    some core point within `eps`; noise has no core point within `eps`. Any
    valid border assignment passes, because DBSCAN's is order-dependent;
  - linkage: each merge joins a closest pair of current clusters under the
    linkage, recomputed from the definition. Any tie-breaking passes.
- **Brute-force oracle** (`clustering.brute_force`). For k-means, every
  partition of n objects into exactly k non-empty clusters (n ≤ 10 or so). For
  k-medoids and k-center, every set of k medoids or centres. Exact k-means and
  the DP agree with it on one-dimensional instances.
- **k-means algorithms.**
  - Seeding: uniform without replacement, k-means++ (Arthur and Vassilvitskii
    2007), and greedy k-means++ with 2 + ⌊ln k⌋ candidates per step, as in
    scikit-learn.
  - Lloyd: stops when no assignment changes, or at an iteration limit. An
    empty cluster takes the point with the largest squared distance to its
    current centroid, lowest index first on ties.
  - Hamerly (2010): the same iterates as Lloyd, with distance bounds that skip
    computations. Tests compare it with Lloyd step by step.
  - Mini-batch (Sculley 2010): per-centre step 1/count, a fixed batch size and
    an iteration limit.
  - e-means: follows Faiss's reference code. Read
    [background/e-means.md](background/e-means.md) before implementing or
    measuring it. Its scaling laws give B and α₀ by default; callers may set
    both, and small tests must.
  - Exact one-dimensional k-means: the O(k·n log n) divide-and-conquer DP of
    Grønlund et al. (2017), after sorting. It reports `Optimal`. Segment costs
    must be numerically stable: the raw `Σx² − (Σx)²/m` formula cancels badly
    for large, close values, so centre the data or use compensated sums, and
    document what `Optimal` means in floating point.
  - Lloyd, Hamerly, mini-batch and e-means report `Feasible`: they find local
    optima.
- **k-medoids.** FasterPAM (Schubert and Rousseeuw 2021) with BUILD or random
  initialisation, over `Dissimilarity<C>` with exact `i64` costs. It reports
  `Feasible`.
- **k-center.** Gonzalez's farthest-first traversal (1985). The 2-approximation
  and its certificate need the triangle inequality: the (k+1)-th chosen object
  is at distance r from every chosen centre, so the k+1 objects are pairwise at
  least r apart, and in a metric the optimum is at least r/2 (for `i64`,
  ⌈r/2⌉). A `Dissimilarity` records whether it is known to be a metric: one
  built from points with unrounded Euclidean distance, or from shortest-path
  distances (pmed files), is; squared Euclidean, Euclidean rounded to integers
  (rounding can break the triangle inequality) and caller-supplied matrices
  are not, unless the caller declares it. Only a metric matrix gets the certified bound;
  the checker verifies the certificate's pairwise distances.
- **DBSCAN** (Ester et al. 1996): `eps` and `min_points` over a
  `Dissimilarity`, with range queries by scanning the matrix row.
- **Linkage.** Single linkage by Prim's algorithm on the dense matrix, O(n²)
  time and O(n) extra space. Complete, average and Ward linkage by the
  nearest-neighbour chain algorithm with Lance-Williams updates (Müllner 2011),
  O(n²). Single and complete linkage are generic over `Cost`; average and Ward
  divide, so they use `f64`. Single-linkage heights are tested against the
  sorted weights of `campion-graph`'s minimum spanning forest.
- **Randomness.** Randomised algorithms take a `u64` seed and use a small
  documented generator inside the crate, so a seed gives the same result across
  dependency upgrades and platforms. Tests use the `campion-testkit` seed
  conventions.
- **Parallelism** (user decision, 2026-11-12). A `parallel` feature, off by
  default, runs k-means assignment and the matrix construction on rayon. Work
  is split into chunks of a fixed size that does not depend on the thread
  count, and partial sums are combined in chunk order, so the parallel and
  serial builds give bit-identical results. The serial code uses this chunked
  reduction from the first k-means task, so adding the feature changes no
  result.
- **Limits.** `campion_core::Limits` has `time` and `nodes` only, and
  `Limits.nodes` caps each algorithm's own work unit, the one
  `statistics.nodes` counts (the rule in `docs/conventions.md`, "Work
  limits"). Lloyd and Hamerly count completed iterations, mini-batch and
  e-means training batches, FasterPAM passes, k-means 1-D rows of the
  programme after the first, and brute force partitions. Where `Options` also
  caps iterations or batches, the tighter of the two applies; convergence and
  training parameters stay in `Options` and reach bench runs through the
  entry's `options`. A zero node budget gives `Unknown` for Lloyd, Hamerly,
  k-means 1-D and brute force, and labels from the seeds or the initial medoids, `Feasible`,
  for mini-batch, e-means and FasterPAM. Gonzalez, DBSCAN and linkage run to
  completion; a time limit does not stop them, and the runner refuses a node
  limit. Lloyd's first pass under an expired time limit is unchanged.
- **Formats.**
  - Points: whitespace-separated text, one point per line, through an Iris
    spec (Fränti's clustering benchmark files use this); and hand-written
    readers for TEXMEX `.fvecs`/`.bvecs` and the `.fbin` format of the
    big-ann-benchmarks DEEP files. Writers for text and `.fvecs`.
  - Dissimilarities: OR-Library p-median files, read as a graph whose all-pairs
    shortest distances, from `campion-path-search`'s Floyd-Warshall, form the
    `i64` matrix. This makes `campion-clustering` depend on
    `campion-path-search`, which the architecture allows between families.
  - Clusterings: one label per line.
- **Run parameters** (user decision, 2026-11-12). k, the seed, the
  initialisation, DBSCAN's `eps` and `min_points` and similar settings are not
  part of the data file, because public files cannot carry them. The command
  takes them as options. A bench manifest entry takes them in an optional
  `options` table, for example `options = { k = 15, seed = 1 }`. `campion-bench`
  builds the adapter from it and the run record stores the options, so a
  recorded run can be repeated. The table belongs to `campion-bench` and the
  runner, not to clustering, so later families can use it.
- **Solver ids.** `clustering.brute_force`, `clustering.kmeans_1d`,
  `clustering.lloyd`, `clustering.hamerly`, `clustering.minibatch`,
  `clustering.e_means`, `clustering.fasterpam`, `clustering.gonzalez`,
  `clustering.dbscan` and `clustering.linkage`. Seeding is an option of the
  k-means solvers, not a solver.
- **Benchmarks.**
  - Fränti's clustering basic benchmark (S1–S4, A1–A3, Unbalance, Birch,
    DIM-sets), https://cs.uef.fi/sipu/datasets/, with best known SSE values
    from the literature (*Unverified*: confirm each value and its source before
    a manifest records it).
  - SIFT1M (TEXMEX) and DEEP subsets with k between 4√n and 32√n, as in the
    e-means paper. They are fetched only, never committed.
  - OR-Library pmed1–40 for k-medoids, with Beasley's known optima; the same
    instances for k-center (published p-center optima are *Unverified*).
  - Generated one-dimensional instances, with DP optima as known values.
- **Next work** (decided 2026-12-12 after the external review).
  - Python keeps an integer DBSCAN `eps` exact on an `int64` matrix, and both
    bindings get a separate `dbscan_plane` entry point for 2-D points, never
    chosen by array shape.
  - Quality before speed: seeded best-of-r Lloyd restarts are measured at equal
    assignment counts first, then tiled centroid comparisons in the assignment
    kernel, bit-identical to the current one. A norm-and-dot-product
    assignment is only ever a separate opt-in experiment with its own accuracy
    checks. Elkan and Yinyang bounds wait until pruning counters justify their
    memory.
- **e-means at preview** (user decision, 2026-12-29). e-means is promoted to
  preview for the measured regime (`clustering-029`): n = 100,000 and k = 4096
  on SIFT and DEEP subsets. The evidence (`clustering-011`) is the epochs and
  wall time to match Lloyd@25's SSE over five seeds, and an opt-in Tier 2
  comparison of SSE with Faiss's `NumpyEmeans` through the `emeans` Python
  dependency group (`faiss-cpu`). Its limits: no other size was measured, the
  seconds come from a heavily loaded machine, and Faiss was 5 to 11 times
  faster. `docs/algorithms/clustering-e-means.md` holds the figures.
- **Cross-checks.** `just crosscheck` gains scikit-learn (k-means,
  mini-batch k-means, DBSCAN) and SciPy (linkage) comparisons on generated
  instances. k-means comparisons use fixed initial centroids, so Lloyd's
  iterates match exactly.
- **Python input** (user decision, 2026-11-12). The Python bindings take
  points as NumPy arrays of shape (n, d), `float32` or `float64`, without
  copying, through the `numpy` crate in `campion-python`. Dissimilarity
  matrices come in as square NumPy arrays.
- **Placement and maturity.** As `path-search-001` did for Dijkstra, the
  classic algorithms live at their public module paths and enter
  `algorithms.toml` when they land; until `promote`, the crate has
  `publish = false` and the facade's `clustering` feature is off by default.
  e-means started in `experimental::`, behind an `experimental` feature, and
  moved to `campion_clustering::e_means` on promotion. The crate no longer has
  that module or feature.
- **Zero-copy input.** Solver entry points accept validated borrowed
  row-major coordinates as well as owned `Points`, so the Python binding can
  solve straight from a NumPy buffer.
- **Agreement metrics** (user decision, 2026-11-30). `campion-clustering`
  owns the adjusted Rand index (exact, from pair counts) and normalised mutual
  information (`f64`) over two label vectors; `campion-network` reuses them
  for graph partitions (`network-009`), a family-to-family dependency the
  architecture allows. Clustering benchmarks report agreement with
  ground-truth labels where a manifest instance has them (Fränti's sets do).
  Tasks: `clustering-023`, `clustering-024`.

## Open questions

None at present.

## Testing

Broader regression coverage, because k-means variants differ by small
numerical choices that only cross-checks expose:

- checkers tested against wrong costs, invalid labels and invalid DBSCAN or
  dendrogram outputs;
- every exact solver against the brute-force oracle on small generated
  instances, and the one-dimensional DP against the oracle on 1-D data;
- every heuristic's result accepted by its checker, and never better than the
  oracle's optimum;
- Hamerly against Lloyd, iterate by iterate, in `f32` and `f64`;
- serial against parallel builds, bit for bit;
- property tests over permuted objects: the oracle's optimum and the
  checkers' costs do not change;
- e-means: the schedule, the scaling laws and revival tested against values
  computed by hand from the background file, and quality checked against Lloyd
  on generated Gaussian mixtures;
- Tier 2 cross-checks against scikit-learn, SciPy and Faiss as above.

Generators, behind the `generators` feature: Gaussian mixtures, uniform
points, one-dimensional points, and random integer dissimilarity matrices,
following `crates/campion-graph/src/generators.rs`.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. Run `just crosscheck` for cross-check changes. For records,
run `git diff --check` and `zdev check --format json`.

## Background

- [background/e-means.md](background/e-means.md): the e-means update,
  schedule, scaling-law constants, revival and finalisation, as the paper and
  Faiss's code give them. Read it for any e-means task.

## Sources

- Arthur and Vassilvitskii, "k-means++: the advantages of careful seeding",
  SODA 2007.
- Hamerly, "Making k-means even faster", SDM 2010.
- Sculley, "Web-scale k-means clustering", WWW 2010.
- Grønlund, Larsen, Mathiasen, Nielsen, Schneider and Song, "Fast exact
  k-means, k-medians and Bregman divergence clustering in 1D",
  https://arxiv.org/abs/1701.07204.
- Wang and Song, "Ckmeans.1d.dp: optimal k-means clustering in one dimension
  by dynamic programming", The R Journal 3(2), 2011.
- Schubert and Rousseeuw, "Fast and eager k-medoids clustering: O(k) runtime
  improvement of the PAM, CLARA, and CLARANS algorithms", Information Systems
  101, 2021.
- Gonzalez, "Clustering to minimize the maximum intercluster distance",
  Theoretical Computer Science 38, 1985.
- Ester, Kriegel, Sander and Xu, "A density-based algorithm for discovering
  clusters in large spatial databases with noise", KDD 1996.
- Müllner, "Modern hierarchical, agglomerative clustering algorithms",
  https://arxiv.org/abs/1109.2378.
- Bessa et al., "e-means: outperforming k-means (in one-tenth the epochs)",
  https://arxiv.org/abs/2611.09501, and Faiss `contrib/e_means`.
- Fränti and Sieranoja, "K-means properties on six clustering benchmark
  datasets", Applied Intelligence 48, 2018.
- Beasley, OR-Library p-median instances,
  http://people.brunel.ac.uk/~mastjjb/jeb/orlib/pmedinfo.html.
