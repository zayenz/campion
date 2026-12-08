# Campion architecture

This document records the overall structure of Campion: how the workspace is
divided into crates, where the Python and C++ bindings sit, how experimental
work is kept apart from stable work, and the shared infrastructure for formats,
testing, benchmarking and proofs. The short records in [`adr/`](adr/README.md)
give the reasons for each decision. The PBQP solver has its own plan.

## Purpose

Campion is a place to develop combinatorial algorithms and solvers side by
side, as tested and benchmarked work: combinatorial optimisation, graphs,
inference and, later, proofs. The core is Rust, with Python and C++ bindings.
The first solver is for Partitioned Boolean Quadratic Programming (PBQP).

## Principles

- **Library first.** Rust APIs come first: typed models, solvers and reusable
  workspaces. Instance files, the command line, benchmarks and the bindings are
  thin layers over the library.
- **One crate per problem class.** A family crate holds one problem class: its
  model, its formats and all of its solvers. Related problem classes get their
  own crates and converters between them, rather than an early general model.
- **Thin shared core.** Only vocabulary that every family uses goes in
  `campion-core`. Shared building blocks such as graphs get their own
  foundation crates.
- **Crates appear when a consumer needs them.** The layout below names the
  intended crates; each is created when the first piece of work needs it.
- **No constraint programming engine.** Campion has no propagation framework
  or search tree. Constraint programming belongs to vallmo, which may build on
  Campion.

## Crates and layers

```
            campion-cli   campion-bench   bindings (Python, C++)
                   \           |           /
                    campion-runner    campion (facade)
                              \         /
          family crates: campion-pbqp, campion-path-search, …
                              |
   foundation crates: campion-graph, campion-proof, campion-random, …
                              |
                         campion-core

   campion-testkit: development-only, used by the tests of every layer
```

| Crate | Layer | Role | Published |
|---|---|---|---|
| `campion-core` | core | Shared vocabulary (below) | yes |
| `campion-graph` | foundation | Graph data structures and graph algorithms | yes |
| `campion-proof` | foundation | VeriPB proof logging | yes |
| `campion-random` | foundation | The seeded SplitMix64 generator of every family's instance generators | yes |
| `campion-geometry` | foundation | 2-D points, boxes and segments with exact predicates, and an R-tree ([geometry](geometry.md)) | yes |
| `campion-linear` | foundation | Exact integer linear algebra: fraction-free Gauss-Jordan elimination | yes |
| `campion-pbqp` | family | The PBQP model, formats and solvers | yes |
| `campion-path-search` | family | Shortest and longest paths on `campion-graph` graphs | yes |
| `campion-flow` | family | Minimum-cost flow, transportation and b-matching | yes |
| `campion-network` | family | Network analysis: distances, centralities, modularity, and Louvain and Leiden communities | yes |
| `campion-project-scheduling` | family | CPM, temporal networks and RCPSP | yes |
| `campion-machine-scheduling` | family | Single-machine, parallel-machine and fixed-interval scheduling | yes |
| `campion-shop-scheduling` | family | Flow, job and open shops (planned) | yes |
| `campion-stable-matching` | family | Stable marriage, hospitals/residents and roommates | yes |
| `campion-clique` | family | Maximum clique, independent set and vertex cover | yes |
| `campion-clustering` | family | k-means, k-medoids and k-center clustering, DBSCAN and hierarchical linkage | yes |
| `campion` | facade | Re-exports each family as `campion::<family>` behind a Cargo feature | yes |
| `campion-runner` | tools | The uniform runner adapter and run record | yes |
| `campion-cli` | tools | The `campion` binary | yes |
| `campion-bench` | tools | Solver benchmarks over instance manifests | no |
| `campion-testkit` | development | Differential testing harness and test helpers | no |
| `campion-python` | bindings | The PyO3 extension `campion._campion` | no (ships as a wheel) |
| `campion-ffi` | bindings | The Diplomat bridge for C and C++ | no (ships as a C++ package) |

A crate may depend only on crates in lower layers. A family may depend on
other families when the problems are related, for example to convert between
them, as long as there are no cycles. A family's optional `runner` feature is
the one exception: it depends on `campion-runner` to implement the adapter
there, and `campion-runner` itself never depends on a family.

`campion-graph` holds algorithms as well as data structures, so it follows the
family rules below: the same features, an oracle, a registry entry per solver
and the maturity gates, including the `runner` exception. It stays
below the families so that they can build on its graphs. A group of graph
algorithms becomes its own family crate when it is a problem class in its own
right rather than a building block, as `campion-path-search` is. Other families
may follow.

### `campion-core`

Core holds only what every family shares:

- **Costs and values.** A `Cost` trait for ordered, additive costs with an
  explicit infinity and defined overflow behaviour (checked or saturating),
  implemented for exact integers (`i64` and `i128`, and later arbitrary
  precision) and for `f64`. Exact integers are the primary choice; proofs
  require them. PBQP proofs cover `i64` and `i128`; only `i64` has certificates. `i128`
  holds PBQP instances whose summed costs exceed `i64`: `campion pbqp solve`
  and `campion-bench` select it with `--cost-type i128`, and an `i64` run of
  such an instance names that option in its range error. `Lex<K>` is a
  lexicographic cost of `K` `i64` priorities, compared in priority order,
  for PBQP objectives that no weight may trade off: the CLI and
  `campion-bench` select it with `--cost-type lex` at width 2, 4 or 8, the
  smallest that holds the file's `cost lex W` line. Its instance builder
  keeps each component's summed magnitude within 2⁴⁷, and it has neither
  proofs, certificates nor VAC; `campion_pbqp::lex` folds it into one exact
  `i128` for those and for other formats. Families are generic over `Cost`. A `HalvableCost` sub-trait adds
  the exact halving that blossom duals need.
- **Solving vocabulary.** Solve status and outcome (optimal, feasible,
  infeasible, unknown), the objective's direction (minimise or maximise),
  limits and budgets, cancellation, and statistics. An outcome carries the
  proven bound on the optimum in the problem's direction, a lower bound when
  minimising and an upper bound when maximising, with an optional dual witness
  of a type the solver chooses (`()` when it has none).
  Cancellation is not built yet: `Limits` in `campion-core/src/solve.rs` has
  only `time` and `nodes`.
- **Solution checking.** A trait for checking a claimed solution against its
  model, recomputing its cost and declaring the objective's direction. Every
  family implements it.

Core holds no graphs, file formats, generic solver traits, serialisation
schemas or binding code.

### Family crates

A family crate is named `campion-<problem>`, for example `campion-pbqp`. It
contains:

- the model and its builder API;
- its solvers, one module each, with concrete idiomatic APIs that use the core
  vocabulary (there is no generic `Solver` trait);
- solution checking for its model;
- readers for the existing text formats of its problem, through Iris, and
  hand-written writers (see [Instance formats](#instance-formats));
- an exhaustive brute-force oracle for small instances;
- instance generators;
- its runner adapter;
- speculative algorithms in an `experimental` module, when it has any.

Features of a family crate:

| Feature | Enables | Default |
|---|---|---|
| `formats` | Iris readers and the writers | yes |
| `runner` | The `campion-runner` adapter | no |
| `generators` | Instance generators, shared by tests and benchmarks | no |
| `proof` | Proof logging through `campion-proof` | no |
| `experimental` | The `experimental` module | no |

A crate declares only the features that gate some of its code.

### Family API conventions

The first families were written in parallel without a written convention, and
the review of 2026-11-14 found the same choices made differently. New code
follows the practice most of them share:

- **Entry points.** A solver module has a free `solve(&instance, ...)`. Where a
  family has several problems, a descriptive verb replaces `solve`, such as
  `flow::maximum_flow` in `campion-graph` or `dijkstra::shortest_paths` in
  `campion-path-search`.
- **Workspaces.** An embeddable algorithm also has an `XWorkspace` whose method
  has the same verb, such as `FlowWorkspace::maximum_flow` beside
  `flow::maximum_flow` and `SspWorkspace::solve` beside `ssp::solve`.
- **Polynomial algorithms** run to completion and take no `Limits`. They return
  a family outcome enum whose alternatives carry their certificates, such as
  `FlowOutcome` in `campion-flow`.
- **Search and heuristic solvers** take `Limits` and return core's `Report`.
- **Checks** are methods `model.check_<certificate>()` on the model, beside its
  `SolutionChecker` impl, such as `Instance::check_cut` for maximum flow.
- **Settings** are a struct named `Options`.
- **Features** come from the table above: `formats` (default), `runner`,
  `generators` and `proof`, and `experimental` for an `experimental` module,
  each declared only when it gates code.
- **Solver ids** are `<family>.<algorithm>`, such as `flow.ssp`, where the
  family is the crate name without `campion-`.

Known deviations, recorded here and left as they are:

- `campion-pbqp/src/heuristic.rs` and `campion-pbqp/src/exact.rs` name their
  settings `Config`.
- `campion-network/src/pagerank.rs`, `campion-network/src/katz.rs`,
  `campion-network/src/eigenvector.rs` and `campion-network/src/hits.rs` name
  their settings `PageRankOptions`, `KatzOptions`, `EigenvectorOptions` and
  `HitsOptions`.
- `campion-project-scheduling/src/cpm/check.rs` and
  `campion-project-scheduling/src/stn/check.rs` have free `check` functions,
  as do `campion-network/src/pagerank/check.rs`,
  `campion-network/src/katz/check.rs`,
  `campion-network/src/diameter/check.rs`,
  `campion-network/src/hits/check.rs` and
  `campion-path-search/src/contraction_hierarchy/check.rs` (`check_query`).
- In `algorithms.toml`, the solver ids of `campion-stable-matching` start
  `stable.`, those of `campion-project-scheduling` `project.` and those of
  `campion-machine-scheduling` `machine.`.
- `campion-flow/src/bipartite.rs` names its result `Outcome`, which shadows
  core's `Outcome`.
- `campion-graph/src/closure.rs` is fixed to `i64` instead of generic over
  `Cost`.
- `campion-network/src/louvain.rs` is a heuristic that runs to completion, so
  it takes no `Limits` and returns its `Communities`, whose exact modularity is
  an `i128`; its adapter reports the outcome as feasible.
- `campion-network/src/leiden.rs` is likewise a heuristic that runs to
  completion, takes no `Limits` and returns its `Communities` with an exact
  `i128` quality. Its refinement draws with `f64` `exp`, so a seed repeats its
  result on one platform but not necessarily across platforms.

Open points, for the user to decide:

- **What `Limits::nodes` counts in a heuristic.** Two briefs settle it
  differently. The scheduling brief (`.zdev/scheduling/brief.md`) counts one
  tabu iteration as one node, so that a node budget gives repeatable runs. The
  clustering brief (`.zdev/clustering/brief.md`, "Parallelism" and the Limits
  note beside it) does not reinterpret `Limits.nodes` as iterations: iteration
  caps belong to each algorithm's `Options`, as
  `campion-clustering/src/lloyd.rs` does with `Options::max_iterations`.
- **Cancellation.** Core lists it in its vocabulary, but `Limits` has only
  `time` and `nodes`, and no solver can be cancelled yet.

### Embedding in other solvers

Algorithms that other solvers reuse inside their own loops, such as matching,
flows and PBQP bounds inside vallmo propagators, expose embeddable APIs:

- reusable workspaces with no allocation per call;
- incremental updates where the algorithm supports them;
- deterministic results;
- no global state;
- a witness for each answer that a host can check or explain with, such as
  an infeasibility or optimality certificate, because a lazy-clause-generation
  host needs an explanation for every inference.

The existing workspaces and their witnesses follow. A gap means that the
workspace returns its answer with no witness.

| Workspace | Crate | Infeasibility witness | Optimality witness |
|---|---|---|---|
| `MatchingWorkspace` (Hopcroft-Karp) | `campion-graph` | Hall set of a free node (`hall_set`, `check_hall_set`) | König cover (`cover`, `check_cover`) |
| `GeneralMatchingWorkspace` (Edmonds) | `campion-graph` | Not applicable | Gallai-Edmonds barrier (`barrier`, `check_barrier`) |
| `WeightedMatchingWorkspace` (blossom) | `campion-graph` | Not applicable | Duals (`duals`, which allocates) and, for maximum cardinality, a barrier |
| `AssignmentWorkspace`, `DenseAssignmentWorkspace` | `campion-graph` | Violator set (`violator`, `check_violator`) | Potentials (`check_potentials`) |
| `FlowWorkspace` (Dinic) | `campion-graph` | Path of infinite arcs (`infinite_path`, `check_path`) | Minimum cuts (`closest_to_source`, `closest_to_sink`, `check_cut`) |
| `PushRelabelWorkspace` | `campion-graph` | Path of infinite arcs (`infinite_path`, `check_path`) | Minimum cuts (`closest_to_source`, `closest_to_sink`, `check_cut`) |
| `SccWorkspace` | `campion-graph` | Cycle against a topological order (`cycle`, `check_cycle`) | Gap for the components |
| `DecompositionWorkspace` (Dulmage-Mendelsohn) | `campion-graph` | Not applicable | Gap |
| `TriangleWorkspace` | `campion-graph` | Not applicable | Gap |
| `TrussWorkspace` | `campion-graph` | Not applicable | Peeling order (`order`, `check_decomposition`) |
| `BfsWorkspace` | `campion-graph` | Not applicable | Gap |
| `EliminationWorkspace` | `campion-linear` | Gap: no multipliers for a rational inconsistency | Not applicable |
| `DijkstraWorkspace` | `campion-path-search` | Negative edge, as an error | Distances and parents (`check_shortest_paths`) |
| `QueryWorkspace` (contraction hierarchy) | `campion-path-search` | Gap for an unreachable target | Gap: `check_query` reruns Dijkstra |
| `AStarWorkspace`, `BidirectionalWorkspace` | `campion-path-search` | Gap for an unreachable target | Gap: `check_query` reruns Dijkstra |
| `DifferenceConstraints` | `campion-path-search` | Negative cycle through the rejected constraint (`Addition::Rejected`) | Feasible potentials (`potentials`) |
| `SspWorkspace` | `campion-flow` | Infeasible cut (`check_infeasible`); negative cycle when unbounded (`check_unbounded`) | Potentials (`check_optimal`) |
| `PageRankWorkspace` | `campion-network` | Not applicable | Residual error bound (`pagerank::check`) |
| `KatzWorkspace` | `campion-network` | Not applicable | Residual error bound (`katz::check`) |
| `EigenvectorWorkspace` | `campion-network` | Not applicable | Gap: residual reported, no check |
| `DiameterWorkspace` | `campion-network` | Not applicable | Bound log, or a search from every node of a digraph (`diameter::check`) |
| `EccentricityWorkspace` | `campion-network` | Not applicable | Gap: no check |
| `ClosenessWorkspace` | `campion-network` | Not applicable | Gap: no check |
| `BetweennessWorkspace` | `campion-network` | Not applicable | Gap: no check |
| `HitsWorkspace` | `campion-network` | Not applicable | Residuals of both eigen-equations (`hits::check`) |
| `LouvainWorkspace` | `campion-network` | Not applicable | Not applicable: a heuristic; tests check its post-conditions |
| `LeidenWorkspace` | `campion-network` | Not applicable | Not applicable: a heuristic; tests check its post-conditions |

## Runner and command line

Library APIs stay concrete. Harnesses drive every solver through
`campion-runner` instead. It defines an adapter trait (instance in; outcome,
statistics and certificate out, with the solver's objective direction and
witness type) and a versioned JSON run record, which carries the direction,
the bound and its witness. Each family
implements the adapter behind its `runner` feature. The runner opens files and
decompresses them (gzip, xz, zstd) before passing the text to the family's
reader.

`campion-cli` builds a single `campion` binary with a subcommand per family,
for example `campion pbqp solve instance.pbqp`. `campion-bench` uses the same
runner, so a command-line run and a benchmark run of a solver behave alike.

`solve` prints a summary, or the JSON run record with `--json`. Its exit code
tells scripts how the run ended:

| Exit code | Meaning |
| --- | --- |
| 0 | A solution was found, whether or not it is proven optimal |
| 1 | The instance could not be read or solved |
| 2 | The command line is invalid |
| 3 | The instance is infeasible |
| 4 | The solver stopped without a solution or a proof |

## Instance formats

Campion reads text instance files with [Iris](https://github.com/Gecode/iris),
the declarative reader-spec language from Gecode. The aim is to read existing
formats easily and to share that work with Gecode:

- A family crate owns the reader specs (`.iris` files) for the formats of its
  problem, in its `formats/` directory, and checks them at compile time with
  the `gecode_iris::iris!` macro. It maps the Iris data to its model.
- If Iris's format library already has a spec for a format, the family uses
  it. General formats that Campion needs, such as DIMACS graph formats, are
  contributed to that library.
- Iris reads text only. Writers, and any binary formats, are hand-written in
  the family crate.
- C++ and Python users can read the same formats with the Iris C++ and Python
  libraries and the same reader specs.

## Bindings

### Python

One PyO3 extension crate, `campion-python`, builds `campion._campion`. Each
family has a binding module inside it, exposed as `campion.pbqp`,
`campion.graph` and so on, with typed Python wrappers and stubs on top. There
is one wheel, named `campion`. One extension is needed because separately
compiled extensions cannot share Rust types: a `campion.graph.Graph` must be
the same type when it is passed to `campion.pbqp`.

### C++

One bridge crate, `campion-ffi`, uses
[Diplomat](https://github.com/rust-diplomat/diplomat) to generate a C ABI, a C
header and a header-only C++ API over it. The C++ API has RAII handles, string
views and spans, optional values, result types instead of exceptions, and
callbacks. There is one library for every family, with a header directory per
family (`campion/pbqp/…`). One library is needed because shared types such as
graphs must be one opaque type, and because several Rust static libraries in
one program conflict.

- The Diplomat version is pinned and the generated headers are committed. A
  check regenerates them and compares the result.
- Panics are caught at the boundary and returned as errors.
- Generic APIs are fixed to concrete types at the boundary, for example `i64`
  and `f64` costs.
- The C++ baseline is C++23, matching the Iris C++ library.
- If Diplomat gets in the way of one function, that function can drop to
  plain `extern "C"` code.

A C++ consumer links one CMake target:

```cmake
find_package(Campion REQUIRED)
target_link_libraries(my_solver PRIVATE Campion::campion)
```

Releases ship prebuilt archives (`include/`, a static library and
`lib/cmake/Campion/CampionConfig.cmake`), so C++ consumers need no Rust
toolchain. `just cpp-archive` builds one for the host under `target/archive`.
Its `CampionConfigVersion.cmake` makes `find_package(Campion 0.x)` accept the
same minor version only. Building from source through Corrosion remains
available to anyone who has Rust. Conan and pkg-config packages can follow;
vcpkg would need Rust on the build machine and is not planned.

### What bindings expose

Bindings expose preview and stable algorithms, and mark preview ones as such.
They never expose experimental algorithms.

## Maturity

Every algorithm has one of three maturity levels:

| Level | Meaning | Gate to enter |
|---|---|---|
| experimental | Being explored; may change or disappear | An entry in the registry naming its source or paper; tests against the family's oracle on small instances; a runner adapter |
| preview | Usable and measured; the API may still change | Property and cross-check tests; recorded results on the family's benchmark set; a documentation page; reachable from the command line |
| stable | Supported | A reviewed API; Python and C++ bindings; semantic-versioning guarantees |

- The registry is one file, `algorithms.toml` at the repository root, with an
  entry per algorithm: identifier, family, module path, maturity level and
  source. A test keeps it consistent with the code, and fails when a solver
  that a runner adapter exposes has no entry.
- A solver gets its entry, at experimental, in the task that makes it
  runnable. A promotion task changes the level; it does not add the entry.
- Ordinary new algorithms live at their final module path. Speculative work
  lives in its own family's crate under `experimental::`, behind the
  `experimental` feature, which is never in default features, the bindings or
  the facade's defaults. There is no cross-family "misc" or "experimental"
  crate.
- A family's brute-force oracle stays at its oracle module path at any
  maturity level, because every family crate needs its oracle. Its level is
  still recorded in `algorithms.toml`, and the binding restrictions and
  promotion gates still apply.
- An experimental algorithm that breaks CI is fixed or deleted. Deleted code
  remains in the git history.
- A new family crate stays unpublished until it has a preview algorithm. The
  facade's default features enable the published families.

## Versioning and releases

All published crates, the `campion` wheel and the C++ archive share one
version, as in Zincite. Before 1.0, a breaking change bumps the minor version.
One changelog has a section per family.

## Testing

- **`campion-testkit`** (unpublished) holds the differential-testing harness,
  proptest helpers, seeded random-number conventions and certificate checks.
- **Families** supply their own instance generators (behind `generators`),
  which draw from `campion-random`, and brute-force oracles.
- **Tier 1, every CI run:** unit tests, and property tests against the
  oracles.
- **Tier 2, opt-in or nightly:** cross-checks against external reference
  solvers run as subprocesses, such as toulbar2 or CP-SAT and MIP encodings,
  and proof checking with VeriPB or CakePB. `just crosscheck` compares every
  graph, network and path-search command with NetworkX or SciPy, and both minimum-cost flow
  solvers with NetworkX and OR-tools, on the instances of their manifests, and
  Lloyd, Hamerly, mini-batch k-means and DBSCAN with scikit-learn and the four
  linkages with SciPy, on generated instances, through the optional `crosscheck` dependency group. `just crosscheck-toulbar2`
  compares the exact PBQP solver with toulbar2 on generated and public
  instances, through the optional `toulbar2` dependency group, and prints the
  solve times of both. `just crosscheck-stable-matching` compares Gale-Shapley
  and stable roommates with the Python `matching` package on the instances of
  their manifests, through the optional `stable-matching` dependency group, and
  fails on an instance that `matching` cannot take. The roommates instances with
  incomplete lists, which it cannot take, have a manifest of their own.
  `just crosscheck-emeans` compares experimental e-means with Faiss's
  `NumpyEmeans` on SIFT and DEEP subsets, through the optional `emeans`
  dependency group, by median nearest-final-centroid SSE over seeds, within a
  tolerance set by their seed-to-seed spread.
  `just veripb` installs the pinned VeriPB into `target/tools` and checks the
  OPB encodings of the PBQP fixtures and
  campion-proof's hand-written proofs with it. `just proof-check` solves a
  manifest's PBQP instances with the six proof-logging solvers, by default
  `benchmarks/pbqp-proof.toml`, with and without proof mode, and reports the
  solve times, proof sizes and VeriPB times, and the proofs that VeriPB
  accepts, rejects or times out on.

## Benchmarking

- **Microbenchmarks** live in each crate's `benches/` directory and use divan.
- **Solver benchmarks** run through `campion-bench`, which drives the runner
  over instance sets declared in TOML manifests. `just bench` runs the first
  manifest, `benchmarks/pbqp-generated.toml`, and `just bench <manifest>` runs
  another, such as `benchmarks/graph-kruskal.toml`. A manifest names the one
  solver it runs in its required `solver` field, with the id that run records
  show, and `campion-bench` refuses a missing or unknown id. It sets one time
  limit and an optional node limit for its runs, and an entry gives the instance's source, its checksum
  and its known optimum or best bound. `--cost-type i128` runs a PBQP
  manifest with `i128` costs, as `benchmarks/pbqp-layout-i128.toml` needs,
  and `--cost-type lex` one with `Lex` costs, as
  `benchmarks/pbqp-layout-lex.toml` needs; other solvers refuse both.
- **Sources** are a URL, one member of a `.tar.gz` archive, or a generator with
  its parameters and seed. `curl` fetches a URL. An archive source gives the
  archive's URL, its `sha256` and the member's path inside it, for sets such as
  PSPLIB's that upstream publishes as archives. The cache keeps the archive once
  under its checksum, so the entries that share it fetch it once, and checks it
  before reading it. The member is extracted under the entry's `name`, whose
  suffixes tell the runner the format and any compression as for any other
  entry.
- **Checksums** cover the file as fetched, extracted or generated, before
  decompression. They are checked before anything reads the file, and they
  match what an upstream publishes. An archive source has two: its own covers
  the archive as fetched, and the entry's covers the extracted member. A run
  record's `sha256` covers the decompressed bytes, so the two differ for a
  compressed instance.
- **Known values** are decimal strings holding the real cost, because a TOML
  float would round them. `best_bound` is the cost of the best known solution,
  which is an upper bound on the optimum of a minimising family. The run
  record's direction decides which way the checks run: for a solver that
  maximises, such as `clique.max_clique`, the known values and checks run the
  other way, with recorded costs still the objective's value. A result that
  contradicts a known value is reported, and the run exits with code 3. An
  `i64` or `i128` cost is compared with it exactly, and an `f64` cost matches it within
  a relative tolerance of 1e-9, so that rounding is no contradiction. A
  lexicographic known value is its components joined by commas, such as
  `"0,3,-2"`, compared exactly after padding with zeros.
- **Options** are an entry's optional table of scalar settings, such as
  `options = { k = 15, seed = 1 }`, for settings that an instance file cannot
  carry. `campion-bench` builds the entry's adapter from them. Each solver
  declares the keys it accepts, and an unknown key or a mistyped value stops
  the run before any instance is fetched or solved. A result line stores the
  table as written, so the run can be repeated, and the run record's solver
  fields show the settings the adapter used.
- **Ground truth** is an entry's optional `ground_truth`, a file of the
  instance's true clusters with its URL and `sha256`: a clustering file of
  labels, or a points file of centroids, each point then belonging to its
  nearest, as Fränti's sets give theirs. It is fetched and checked like an
  instance file and never committed. Only the k-means solvers take it, and the
  bench record of each of their runs then holds an `agreement` key with the
  ARI and NMI of the run's labels against it. The key belongs to the
  clustering family: other records leave it out, so their schema is
  unchanged. Ground truth that does not fit the instance stops the run before
  the first solve.
- **Instances** are fetched or materialised into a local cache,
  `target/bench-cache` by default, and never committed, apart from tiny test
  instances. A file reaches the cache only after its checksum passes.
- **Results** are JSON lines, compared between commits. Each line wraps the run
  record with the entry's name, its known value, its options, any
  contradiction, the commit and the hardware. Results are evidence, so they stay out of the repository.
  Run from a clean checkout, so that each line names a commit exactly, and write
  `just bench` output somewhere ignored, such as `target/`. A documentation page
  states the measured figures and their commit, and its manifest reproduces them.
- **Generated checksums** pin both the generator's stream and the output of the
  format writer. A change to either must update the manifests and their known
  values in the same commit, and earlier results are then not comparable.
- Benchmarks are not part of ordinary CI.

## Proofs and certificates

- Every solver result can be checked as a solution certificate through the
  core checking trait.
- Proofs of optimality and infeasibility use pseudo-Boolean proof logging in
  the VeriPB format. This is the format of the Gocht and McCreesh graph solvers
  and the Glasgow constraint solver, and it has a formally verified checker,
  CakePB.
- `campion-proof` writes OPB models and proof steps in VeriPB's proof format
  3.0, and knows nothing of any family. The steps are `soli`, `rup`, `pol`,
  `red` with witnesses and subproofs, and `del`, and a proof concludes bounds
  on the objective, with infeasibility as infinite bounds. Families opt in
  with their `proof` feature, which holds their encoding. Proofs require exact
  integer costs.
- campion-pbqp's `proof` feature writes an `i64` or `i128` instance as an OPB model in
  the local-polytope encoding, and `campion pbqp convert` writes it to an
  `.opb` file.
- The encoding sums parallel edges into one table per node pair, named after
  the pair's lowest edge id, which is also the exact solver's edge order, and
  writes each assumption of a solve as a unit constraint.
- In proof mode, `proof::solve_exact` runs the exact solver and also writes
  the model and a VeriPB proof; `campion pbqp solve --opb --proof` writes both
  files. The proof logs every improving solution, including the RN seed and a
  warm start, the root's removals and Δ-certificate, and the search below the
  root: a RUP clause for each removal by the bound and each search node that
  fails, completes or closes. Under HBFS, a node that a suspended dive
  leaves open keeps its clauses until every branch below it is closed. A
  finished solve proves optimality or infeasibility; a stopped one proves
  the root's lower bound, or under HBFS the larger bound it reports, and the
  last solution's cost. RII is logged with `red` steps: each elimination of a
  node between two neighbours defines a triple literal for each option
  triple, kept with its facts for the whole proof, and its multiples carry
  the created edge's costs into the bound. RM is logged as one such
  elimination per created edge, between the determining neighbour and each
  other neighbour; only `Config::rm`, in no named configuration, runs it.

## Relation to vallmo

vallmo, the planned Rust constraint programming system, may depend on Campion.
Campion never depends on vallmo. The code that turns Campion algorithms into
propagators lives in vallmo. Campion's side of the bargain is the embeddable
APIs described under [Embedding in other solvers](#embedding-in-other-solvers).

The line between them is the same in every family. Campion owns solvers,
bounds, relaxations, checks and building blocks with witnesses, such as
matching and SCC for alldifferent, or Jackson's preemptive schedule and energy
checks for scheduling. vallmo owns every rule whose only purpose is to narrow
domains, such as Régin's alldifferent filtering or edge-finding.

## Repository layout

```
Cargo.toml              workspace
algorithms.toml         maturity registry
crates/
  campion-core/
  campion-graph/
    formats/            Iris reader specs
  campion-proof/
  campion-random/
  campion-geometry/
  campion-linear/
  campion-pbqp/
    formats/            Iris reader specs
  campion-path-search/
  campion-flow/
  campion-project-scheduling/
  campion-machine-scheduling/
  campion-stable-matching/
  campion-clique/
  campion-clustering/
  campion/              facade
  campion-runner/
  campion-cli/          binary `campion`
  campion-bench/
  campion-testkit/
bindings/
  python/               crate campion-python and package campion
  cpp/                  crate campion-ffi, generated headers, CMake package
benchmarks/             instance manifests (results stay out of git)
docs/
  architecture.md
  adr/
  algorithms/           a page per preview or stable algorithm
```

`pyproject.toml` stays at the repository root and points maturin at
`bindings/python`. This layout has been tested with the workspace skeleton:
the Diplomat header check, the CMake and ctest build, `maturin develop` and
pytest, and a wheel built from the sdist all work.

## Build order

Steps 1 to 3 are done; step 4 continues in the `pbqp` area.

1. A thin slice: `campion-core`, `campion-pbqp` with its brute-force solver,
   Iris reading, `campion-testkit`, `campion-runner` and `campion-cli`. The
   brute-force solver is also the family's oracle, so the slice checks it
   with the independent solution checker and known optima.
2. `campion-bench` and the first instance manifests. These come before the
   bindings because bindings expose only preview algorithms, and the preview
   gate needs recorded benchmark results.
3. The same slice through the Python and C++ bindings, including the CMake
   package, to test the binding boundaries before the APIs harden.
4. Stronger PBQP solvers, following the PBQP plan.

`campion-graph` and the families on it follow the `graph` and `path-search`
zdev areas, alongside step 4. PBQP added `campion-proof` for its proof logging.

## Working conventions

- `main` keeps a linear history. Branches are rebased onto `main` before they
  land, and already-published branches are updated with
  `git push --force-with-lease`.
- Campion uses zdev for briefs and tasks. The `structure` area took the
  build-order steps above and now holds work shared between families.
