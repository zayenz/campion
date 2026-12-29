# Testing and benchmarking

Campion splits verification into fast self-contained checks that run on every
change and heavier external cross-checks, proof checks, and benchmarks that run
on demand. See [ADR 0008](adr/0008-tiered-testing.md) and
[ADR 0009](adr/0009-benchmark-manifests.md) for the rationale.

## Testing tiers

`campion-testkit` (unpublished) holds the differential-testing harness, proptest
helpers, seeded random-number conventions, and certificate checks shared across
families. Each family supplies its own brute-force oracle and instance
generators (behind the `generators` feature, drawing from `campion-random`).

### Tier 1: every CI run

`just check` runs formatting, lints, unit tests, property tests against family
oracles, doc builds, and binding tests across Rust, Python, and C++:

- `just rust` — `cargo fmt`, Clippy, workspace tests, experimental clustering
  CLI/bench checks, and `cargo doc` with `-D warnings`.
- `just python` — builds `campion._campion` with maturin, then runs `ruff`,
  `ty`, and `pytest`.
- `just cpp` — checks Diplomat headers, builds via CMake, runs CTest,
  `clang-format`, `clang-tidy`, and tests the prebuilt C++ archive without Rust
  on `PATH`.

### Tier 2: opt-in cross-checks and proof verification

Tier 2 commands compare Campion against external reference solvers or check
generated VeriPB proofs. Each installs only the optional dependency group or
tool it needs:

| Command | Reference tool | What it checks |
|---|---|---|
| `just crosscheck` | NetworkX, SciPy, OR-Tools, scikit-learn (`crosscheck` group) | Graph, network, path-search, and min-cost flow manifests; generated clustering instances (Lloyd, Hamerly, mini-batch, DBSCAN, and hierarchical linkages) |
| `just crosscheck-toulbar2` | toulbar2 (`toulbar2` group) | Exact PBQP solver against toulbar2 on generated and public manifests, printing solve times of both; `--solver` and manifest paths replace the defaults |
| `just crosscheck-stable-matching` | Python `matching` (`stable-matching` group) | Gale-Shapley and stable roommates manifests (incomplete-list roommates live in a separate manifest because `matching` rejects them) |
| `just crosscheck-emeans` | Faiss `NumpyEmeans` (`emeans` group) | Experimental e-means on SIFT and DEEP subsets by median nearest-final-centroid SSE over seeds |
| `just flow-reference` | OR-Tools `SimpleMinCostFlow` (`crosscheck` group) | Times OR-Tools against `campion flow min-cost` with SSP and network simplex on every network of the two min-cost flow manifests, requiring the same cost, and prints medians and paired ratios |
| `just espprc-reference` | ESPPRC at a pinned revision (cloned and built in `target/espprc`) | Solves ESPPRC's bundled fixtures and seeded instances, each with a pricing sequence of repriced costs, with the three resource-constrained path solvers and ESPPRC; checks every path, compares costs with each other and with enumeration, and prints medians and paired ratios |
| `just crosscheck-taillard` | Taillard's published files (fetched into `target/taillard`, pinned by SHA-256 in `benchmarks/taillard-published.txt`) | Every flow-shop and job-shop instance that `generators::taillard` generates from Taillard's seeds equals his published one |
| `just veripb` | VeriPB 3.0.2 (installed to `target/tools`) | OPB encodings of PBQP fixtures and the proof tests of `campion-proof`, `campion-clique` and `campion-machine-scheduling` |
| `just proof-check` | VeriPB 3.0.2 | Runs the proof-logging PBQP solvers on `benchmarks/pbqp-proof.toml` (with and without proof mode) and reports solve times, proof sizes, and VeriPB verdicts |

## Benchmarking

Benchmarks are not part of ordinary CI.

- **Microbenchmarks** live in each crate's `benches/` directory and use `divan`.
- **Solver benchmarks** run through `campion-bench`, which drives solvers
  through `campion-runner` over instance sets declared in TOML manifests under
  `benchmarks/`.

Run a manifest from a clean checkout and redirect its JSON-lines output into an
ignored directory such as `target/`:

```sh
just bench                                            # benchmarks/pbqp-generated.toml
just bench benchmarks/graph-kruskal.toml > target/graph-kruskal.jsonl
just bench benchmarks/pbqp-gap.toml --solver pbqp.dfs_bab_wdeg_edac > target/pbqp-edac.jsonl
just bench benchmarks/pbqp-gap.toml --solver 'pbqp.dfs_bab_wdeg_edac(seed=none)'
just bench benchmarks/pbqp-layout-i128.toml --cost-type i128 > target/pbqp-i128.jsonl
just bench benchmarks/pbqp-layout-lex.toml --cost-type lex > target/pbqp-lex.jsonl
```

### Manifest structure

Each manifest holds one set of instances, one budget and a default solver:

- **`solver`** (required): the solver that runs the entries by default. It is
  the solver id used in run records (for example `graph.kruskal`) or the text of
  an exact PBQP configuration (for example `pbqp.dfs_bab_wdeg_edac(seed=none)`;
  the documentation of `campion_pbqp::exact` defines the text).
  `campion-bench` refuses a missing or unknown solver before fetching any files.
- **`--solver`**: runs another solver of the same family instead, written the
  same way. The checks of options, input and cost type apply to it as to the
  manifest's own solver, before any file is fetched. Choose a solver of the
  same problem: one of another problem that reads the same format, such as
  `graph.edmonds` on a colouring manifest, runs and is compared with known values
  that are not its own. To compare solvers, run one manifest once per solver; do
  not copy the manifest.
- **Limits**: one time limit and an optional node limit applied to every entry.
- **`--cost-type`**: selects `i128` or `lex` for PBQP manifests that need wider
  or lexicographic costs; non-PBQP solvers refuse both flags. `network.louvain`
  and `network.leiden` always record their exact scaled quality as `i128`, with
  its scale in the certificate.

### Instance sources and cache

Each entry specifies a `name`, a source, a `sha256`, and optionally a known
value:

- **URL source**: fetched with `curl`.
- **Archive source**: a `.tar.gz` URL, the archive's `sha256`, and the member
  path inside it (used for corpora such as PSPLIB). The archive is cached once
  under its checksum and verified before extraction. The extracted member is
  stored under the entry's `name`, whose suffixes determine format and
  compression.
- **Largest-component source**: a graph's URL, its `sha256` and the `file` name
  it is cached under, so a URL entry of that name and checksum shares the
  download. The whole graph is fetched and verified, and the entry's file is its
  largest connected component, the one holding the lowest node id on a tie, with
  its nodes numbered from one in ascending id order and its edges in input
  order, written as a DIMACS `p edge` file (used for the diameter of
  disconnected SNAP graphs).
- **Generator source**: a family generator with its parameters and seed.

Instances are fetched or materialised into `target/bench-cache` by default and
are never committed (only tiny test fixtures live in git). A file enters the
cache only after its checksum matches.

### Checksums

Checksums cover the file as fetched, extracted, or generated — before
decompression — so they match upstream checksums and are checked before any
reader runs. An archive source has two checksums: one for the archive as
fetched and one for the extracted member, and a largest-component source has
one for the original graph and one for the component. A run record's `sha256` covers the
decompressed bytes instead, so the two differ for compressed files.

For generated entries, the checksum pins both the generator stream and the
format writer's output. Changing either requires updating the affected manifests
and known values in the same commit, and earlier benchmark results are no longer
comparable.

### Known values and contradictions

Known values are decimal strings holding the exact cost, because TOML floats
would round them. Each has one of three kinds, named by what it establishes
([ADR 0009](adr/0009-benchmark-manifests.md)):

- `optimum` is a proven optimal value from a source independent of the
  manifest's solver.
- `best_known` is the best known feasible cost: the cost of the best known
  solution (an upper bound when minimising, a lower bound when maximising).
  Older manifests write it as `best_bound`, which still parses.
- `regression` is a cost that the manifest's own solver produced earlier. A run
  of that solver must equal it, and a run of another solver through `--solver`
  ignores it and records no known value. A difference is a changed regression
  value, not a contradiction. A value that the solver produced is never recorded
  as an optimum; without an independent optimum, an entry has a regression value
  or none.
- A summary cost, which a run record marks with the cost role `summary`, has no
  optimum, so every known value for it is a regression value, even a count from
  an oracle or from NetworkX. `campion-bench` refuses an `optimum` or
  `best_known` entry for a summary solver before it fetches anything.
- The run record's objective direction determines how checks run; recorded costs
  always store the objective value itself.
- `i64` and `i128` costs are compared exactly; `f64` costs match within a
  relative tolerance of `1e-9`; lexicographic costs are comma-separated
  components such as `"0,3,-2"` compared exactly after zero-padding.
- A result that contradicts an optimum or a best known feasible cost is flagged
  in the JSON line's `contradiction`, and one that changes a regression value in
  its `changed_regression`. Either makes `campion-bench` exit with code 3.

### Entry options and ground truth

- **`options`**: an optional table of scalar settings that an instance file
  cannot carry (such as `options = { k = 15, seed = 1 }`). Each solver declares
  the keys it accepts; an unknown key or mistyped value aborts the run before
  any instance is fetched or solved.
- **`ground_truth`**: an optional URL and `sha256` for clustering benchmarks,
  pointing to a labels file or a centroids file (where each point belongs to its
  nearest centroid, as in Fränti's datasets). Only the k-means solvers accept it
  and add an `agreement` object with ARI and NMI to their bench records. Ground
  truth that does not match the instance aborts the run before the first solve.

### Results

`campion-bench` writes one JSON line per entry to stdout, wrapping the run
record with the entry name, known value, options, any contradiction or changed
regression value, git commit, and hardware details. The run record's
`solver.id` is the effective solver and canonical configuration: the solver that
ran, whether the manifest or `--solver` named it, with an exact PBQP
configuration in its canonical text. Results are evidence, not source, so they
stay out of the repository. Algorithm documentation pages record measured
figures with their commit hash and the manifest that reproduces them.
