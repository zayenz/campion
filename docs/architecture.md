# Campion architecture

Campion is a Rust workspace for combinatorial algorithms and solvers, with
Python and C++ bindings. This document describes how the workspace is layered,
how bindings and proofs attach to the Rust libraries, and where Campion ends and
constraint programming begins.

Related guides:

- [Family conventions & embedding](conventions.md) — family API rules, workspace witnesses, known deviations, and open points
- [Testing & benchmarking](testing-and-benchmarking.md) — Tier 1/2 tests, cross-checks, and `campion-bench` manifests
- [Architecture decision records](adr/README.md) — why each structural choice was made

## Principles

- **Library first.** Rust APIs come first: typed models, solvers, and reusable
  workspaces. Instance files, the command line, benchmarks, and bindings are
  thin layers over the library ([ADR 0001](adr/0001-library-first-crates-per-problem-class.md)).
- **One crate per problem class.** A family crate holds one problem class: its
  model, formats, and solvers. Related problem classes get separate crates and
  converters rather than a premature general model.
- **Thin shared core.** Only vocabulary shared by every family goes in
  `campion-core`. Reusable building blocks such as graphs, geometry, and proof
  writers live in their own foundation crates.
- **No constraint programming engine.** Campion has no general propagation or
  search engine for other code to build on. A family solver may propagate and
  search inside itself for its own problem class, as PBQP branch and bound and
  the maximum-clique branch and bound do. A framework for general constraint
  models belongs to vallmo, which may depend on Campion
  ([ADR 0011](adr/0011-vallmo-depends-on-campion.md)).

## Crates and layers

```text
            campion-cli   campion-bench   bindings (Python, C++)
                   \           |           /
                    campion-runner    campion (facade)
                              \         /
          family crates: campion-pbqp, campion-path-search, ...
                              |
   foundation crates: campion-graph, campion-proof, campion-random, ...
                              |
                         campion-core

   campion-testkit: development-only, used by the tests of every layer
```

| Crate | Layer | Role | Publishable |
|---|---|---|---|
| `campion-core` | core | Shared vocabulary (`Cost`, `Outcome`, `Limits`, `SolutionChecker`) | yes |
| `campion-graph` | foundation | Graph data structures and polynomial graph algorithms | yes |
| `campion-proof` | foundation | VeriPB 3.0 OPB and proof-step writers | yes |
| `campion-random` | foundation | Seeded `SplitMix64` generator for instance generators | yes |
| `campion-geometry` | foundation | 2-D points, boxes, and segments with exact predicates and an R-tree ([geometry](geometry.md)) | yes |
| `campion-linear` | foundation | Exact integer linear algebra: fraction-free Gauss-Jordan elimination | yes |
| `campion-pbqp` | family | Partitioned Boolean Quadratic Programming | yes |
| `campion-path-search` | family | Shortest and longest paths and minimum-ratio cycles on `campion-graph` | yes |
| `campion-flow` | family | Minimum-cost flow, transportation, b-matching, and Chinese postman | yes |
| `campion-network` | family | Distances, centralities, and Louvain/Leiden community detection | yes |
| `campion-project-scheduling` | family | CPM, simple temporal networks, and RCPSP | yes |
| `campion-machine-scheduling` | family | Single-machine, parallel-machine, and fixed-interval scheduling | yes |
| `campion-shop-scheduling` | family | Flow, job, and open shops | yes |
| `campion-resource-constrained-path` | family | Elementary resource-constrained shortest paths on `campion-graph` | no (experimental) |
| `campion-stable-matching` | family | Stable marriage, hospitals/residents, and stable roommates | yes |
| `campion-clique` | family | Maximum clique, independent set, and minimum vertex cover | yes |
| `campion-clustering` | family | k-means (e-means included), k-medoids, k-center, DBSCAN, and hierarchical linkage | yes |
| `campion` | facade | Re-exports each family as `campion::<family>` behind a Cargo feature | yes |
| `campion-runner` | tools | Uniform solver adapter and versioned JSON run record | yes |
| `campion-cli` | tools | The `campion` binary | yes |
| `campion-bench` | tools | Solver benchmark runner over TOML manifests | no |
| `campion-testkit` | development | Differential-testing harness and shared test helpers | no |
| `campion-python` | bindings | PyO3 extension `campion._campion` | wheel (`campion`) |
| `campion-ffi` | bindings | Diplomat C ABI and header-only C++23 package | C++ archive |

A crate depends only on lower layers. A family may depend on another family to
convert between related problems as long as dependencies stay acyclic. The one
upward exception is a family's optional `runner` feature, which depends on
`campion-runner` so the adapter lives in the family crate while `campion-runner`
stays independent of every family.

`campion-graph` holds algorithms alongside data structures, so it follows the
[family rules](conventions.md): family features, an oracle, registry entries,
maturity gates, and the `runner` exception. It stays in the foundation layer so
other families can build on its graph types
([ADR 0014](adr/0014-graph-algorithms-in-a-foundation-crate.md)). A group of
graph algorithms moves into its own family crate once it has a distinct model
and formats of its own, as `campion-path-search` and `campion-flow` did.

## `campion-core`

`campion-core` contains only what every family shares:

- **Costs.** `Cost` defines an ordered, additive cost with an explicit infinity
  and saturating arithmetic, implemented for `i64`, `i128`, `Lex<K>`
  (fixed-width lexicographic `i64` priority vectors, which saturate on the
  leading component and panic when a trailing one leaves `i64`), `HeapLex` (the
  same with a width chosen at run time and its components on the heap), and
  `f64`. Exact integers are the primary choice and are required for proofs; PBQP
  proofs for `Lex<K>` fold it into integers, and `HeapLex` has none
  ([ADR 0012](adr/0012-generic-costs-exact-integers-first.md)). `HalvableCost`
  adds exact halving for blossom duals. `Cost` requires `Clone` rather than
  `Copy`, so a cost may own heap storage, as `HeapLex` does; its documentation
  gives the rules for such costs and lists the code that still requires `Copy`.
- **Solving vocabulary.** Solve status (`Optimal`, `Feasible`, `Infeasible`,
  `Unknown`), `Outcome` with a proven bound and optional solver-chosen dual
  witness (`()` when absent), `Direction` (`Minimise` or `Maximise`), `Limits`
  (`time` and `nodes`) with the `Cancellation` handle beside it, and
  `Statistics`.
- **Solution checking.** `SolutionChecker` validates a claimed solution against
  its model, recomputes its cost, and declares the objective direction.

Core contains no graphs, file formats, generic solver traits, serialisation
schemas, or binding code.

## Runner and command line

Library APIs stay concrete. Harnesses drive solvers uniformly through
`campion-runner`, which defines an `Adapter` trait and a versioned JSON
`RunRecord` carrying the direction, cost role, bound, witness, certificate,
family evidence, and statistics
([ADR 0002](adr/0002-concrete-apis-and-a-uniform-runner.md)). Family evidence
has an explicit kind and holds what `Status` and `Outcome` have no place for,
such as the cut of an infeasible flow network or the flow and cycle that make
one unbounded. A family documents whether it always keeps the payload, as
`graph.planarity` does with its Kuratowski subdivision, or only on request, as
the flow adapters do. The cost role is `objective` by default, and `summary`
for an adapter whose cost condenses a result without an objective, such as a
count; a summary record is never `optimal` and has no bound. Each family
implements its adapter behind its `runner` feature. The runner opens and
decompresses input files (`.gz`, `.xz`, `.zst`) before handing the text to the
family reader.

`campion-cli` builds the single `campion` binary with one subcommand per family
(for example `campion pbqp solve instance.pbqp`). `campion-bench` uses the same
runner, so command-line and benchmark runs behave identically.

`solve` prints a human summary, or the JSON run record with `--json`. Its exit
codes are:

| Exit code | Meaning |
|---|---|
| 0 | A solution was found (optimal or feasible) |
| 1 | The instance could not be read or solved |
| 2 | Invalid command-line arguments |
| 3 | The instance is infeasible |
| 4 | The solver stopped without a solution or proof |
| 5 | The flow network is unbounded (`campion flow min-cost` only) |

A summary run that finds its result exits 0 with the status `feasible`. The
text summary then labels its cost `summary` rather than `cost`.

## Instance formats

Campion reads text instance files with [Gecode Iris](https://github.com/Gecode/iris)
([ADR 0005](adr/0005-instance-formats-through-iris.md)):

- Each family owns the `.iris` reader specs for its problem in `formats/`,
  checked at compile time with `gecode_iris::iris!`, and maps the parsed arrays
  to its model.
- Existing specs from Iris's format library are reused, and general formats
  (such as DIMACS graph formats) are contributed upstream.
- Writers and binary formats are hand-written in the family crate. The binary
  formats are the vector files of `campion-clustering` and OpenGM's HDF5 models
  (`.h5`), for which `campion-pbqp` has a small reader of the part of HDF5 that
  they use ([`formats/opengm.md`](../crates/campion-pbqp/formats/opengm.md)).
- Python and C++ callers can read the same files with Iris's Python and C++
  libraries using the same specs.

## Bindings

Bindings expose preview and stable algorithms (marking preview ones as such)
and never expose experimental algorithms.

### Python

One PyO3 extension crate (`campion-python`) builds `campion._campion`, wrapped
by typed Python modules (`campion.pbqp`, `campion.graph`, and so on) and `.pyi`
stubs in one wheel named `campion`
([ADR 0003](adr/0003-one-python-extension.md)). A single extension is required
so Rust types cross family boundaries without copying — a `campion.graph.Graph`
passed to `campion.path_search` or `campion.flow` is the same Rust type. See
[bindings/python/README.md](../bindings/python/README.md).

### C++

One bridge crate (`campion-ffi`) uses
[Diplomat](https://github.com/rust-diplomat/diplomat) to generate a C ABI and a
header-only C++23 API with RAII handles, spans, optionals, result types (no
exceptions), and callbacks, organised by family under `campion/<family>/`
([ADR 0004](adr/0004-cpp-through-diplomat.md)). One library is required so
shared types stay opaque across families and multiple Rust static libraries do
not collide in the same binary.

- The Diplomat version is pinned in `justfile`; generated headers are committed
  under `bindings/cpp/include/campion` and checked by `just ffi-check`.
- Panics are caught at the FFI boundary and returned as error values.
- Generic Rust APIs are instantiated at concrete cost types (such as `i64` and
  `f64`) at the boundary.
- Functions Diplomat cannot express may drop to plain `extern "C"`.

C++ consumers link `Campion::campion` via `find_package(Campion)` against a
prebuilt archive (no Rust toolchain needed) or via `add_subdirectory(bindings/cpp)`
through Corrosion. See [bindings/cpp/README.md](../bindings/cpp/README.md).

## Maturity

Every runnable algorithm has one of three maturity levels recorded in
[`algorithms.toml`](../algorithms.toml)
([ADR 0006](adr/0006-maturity-levels-and-gates.md)):

| Level | Meaning | Gate to enter |
|---|---|---|
| `experimental` | Being explored; may change or disappear | Registry entry naming its source or paper; tests against the family oracle on small instances; a runner adapter |
| `preview` | Usable and measured; API may still change | Property and cross-check tests; recorded results on the family benchmark set; a page in `docs/algorithms/`; reachable from the CLI |
| `stable` | Supported | Reviewed API; Python and C++ bindings; semantic-versioning guarantees |

- `crates/campion/tests/registry.rs` verifies that `algorithms.toml` matches the
  code and fails if any solver exposed by a runner adapter lacks an entry.
- A solver enters `algorithms.toml` at `experimental` as soon as it is runnable;
  promotion raises its level.
- Ordinary algorithms live at their final module path. Speculative work lives
  under `experimental::` behind the `experimental` feature (never enabled by
  default or in bindings).
- A family's brute-force oracle stays at its oracle module path at any maturity
  level, while still obeying the registry and binding gates.
- A new family crate stays `publish = false` (and off by default in `campion`)
  until it has a preview algorithm.

## Versioning and releases

All publishable crates, the `campion` Python wheel, and the C++ archive share
one lockstep version in the workspace `Cargo.toml`
([ADR 0007](adr/0007-lockstep-versioning.md)). Before 1.0, breaking changes bump
the minor version.

## Proofs and certificates

- Every family checks claimed solutions through `campion_core::SolutionChecker`,
  except `campion-network`. Its results are summaries such as scores, a diameter
  or a residual, not an assignment with an objective, so it checks them with
  `check_<certificate>` methods on `distance::Instance` and `pagerank::Links`,
  which the workspace table in [the conventions](conventions.md) lists.
- Optimality and infeasibility proofs use pseudo-Boolean proof logging in
  [VeriPB](https://gitlab.com/MIAOresearch/software/VeriPB) format 3.0. The
  `just veripb` and `just proof-check` recipes check them with VeriPB 3.0.2
  ([ADR 0010](adr/0010-veripb-proof-logging.md)).
- `campion-proof` writes OPB models and VeriPB proof steps (`soli`, `rup`,
  `pol`, `red` with witnesses and subproofs, `del`) and is independent of all
  problem families.
- Families opt in with a `proof` feature holding their encoding. Proofs require
  exact integer costs (`i64` or `i128`), or exact costs that fold into them:
  PBQP proofs fold `Lex<K>` with weights of their own and stop with an error
  at a search step whose order the fold does not keep. `HeapLex` has no
  proofs, and `campion pbqp solve` refuses to write one for it. For PBQP proof
  logging details, see [PBQP depth-first branch and bound](algorithms/pbqp-dfs-bab.md)
  and [PBQP exact techniques](algorithms/pbqp-exact-techniques.md).

## Relation to vallmo

vallmo, a planned Rust constraint programming system, may depend on Campion;
Campion never depends on vallmo
([ADR 0011](adr/0011-vallmo-depends-on-campion.md)). The boundary is the same in
every family:

- **Campion** owns solvers, bounds, relaxations, checks, and embeddable building
  blocks with witnesses (such as matching and SCC for `alldifferent`, integer
  linear elimination for presolve, or Jackson's preemptive schedule for
  scheduling).
- **vallmo** owns constraint propagators and any rule whose only purpose is
  domain filtering (such as Régin's `alldifferent` filtering or edge-finding).

## Repository layout

```text
Cargo.toml              workspace and shared version
algorithms.toml         algorithm maturity registry
pyproject.toml          Python packaging (points maturin at bindings/python)
justfile                build, check, benchmark, and FFI tasks
crates/
  campion-core/         shared vocabulary
  campion-graph/        foundation: graphs and polynomial graph algorithms
  campion-proof/        foundation: VeriPB OPB and proof writers
  campion-random/       foundation: seeded SplitMix64 RNG
  campion-geometry/     foundation: exact 2-D predicates and R-tree
  campion-linear/       foundation: fraction-free integer Gauss-Jordan elimination
  campion-<family>/     problem families (pbqp, path-search, flow, network,
                        project-scheduling, machine-scheduling,
                        shop-scheduling, resource-constrained-path,
                        stable-matching, clique, clustering)
  campion/              feature-gated facade
  campion-runner/       uniform solver runner and JSON run record
  campion-cli/          `campion` binary
  campion-bench/        benchmark manifest runner
  campion-testkit/      shared test helpers (unpublished)
bindings/
  python/               `campion-python` crate and typed `campion` package
  cpp/                  `campion-ffi` crate, generated headers, CMake package
benchmarks/             TOML instance manifests and cross-check scripts
docs/                   architecture, conventions, testing, ADRs, algorithm pages
site/                   project landing page (zayenz.se/campion/)
assets/                 logo, icons, and social preview
.zdev/                  durable planning areas, briefs, and tasks
```

## Working conventions

- `main` keeps a linear history; rebase branches onto `main` before merging.
- Durable work lives in `.zdev/`; run `zdev status` to inspect open areas.
