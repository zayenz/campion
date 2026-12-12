# Campion structure

[docs/architecture.md](../../docs/architecture.md) and the records in
[docs/adr/](../../docs/adr/README.md) are authoritative for the crate layers,
feature names, binding design, maturity levels and testing tiers. Read the
section that applies before planning a task. This brief records only how the
work is ordered and divided.

## Objective

Carry out steps 1 to 3 of the initial build order (core, PBQP, bindings,
CLI, and benchmarking; see [docs/architecture.md](../../docs/architecture.md)).
Step 4, stronger PBQP solvers, belongs to the `pbqp` area.

Observable success:

- `campion` on the command line reads a PBQP instance, solves it through
  `campion-runner` and reports a run record.
- Python (`campion.pbqp`) and C++ (`campion/pbqp/…`) solve the same instance
  with the same result, and those paths are tested in `just check`.
- A C++ project consumes a prebuilt archive with `find_package(Campion)` and
  no Rust toolchain.
- `campion-bench` runs the solver over a first instance manifest and writes
  JSON-lines run records.
- `algorithms.toml` exists, and a test keeps it consistent with the code.

## Second phase (2026-11-14)

Steps 1 to 3 are done. The area stays open as the home of work shared between
families: the registry rule and its test, shared conventions and documents,
shared crates such as `campion-random`, the command line and benchmark tools,
CI, and the release decision. The tasks come from the review recorded in
[review-2026-11-14.md](../_notes/review-2026-11-14.md). The user settled two
points on 2026-11-14:

- **Registry.** Every runnable solver has an entry in `algorithms.toml` from
  the task that makes it runnable, at experimental. Promotion changes the
  level. `experimental::` placement is for speculative work only.
- **Shared generator.** The seeded generator that families' instance
  generators share lives in its own crate, `campion-random`, so that
  `campion-core` stays vocabulary only.

Bindings stay as the architecture says: Python and C++ at preview.

## Boundaries and non-goals

This area owns everything shared between families:

- `campion-testkit`, `campion-runner`, `campion-cli`, `campion-bench` and the
  `campion` facade;
- the shape of `bindings/python` and `bindings/cpp`, and the CMake package;
- `algorithms.toml` and its consistency test.

The `pbqp` area owns `campion-pbqp` and, as its first consumer, the
`campion-core` vocabulary: the model, formats, oracle, generators and solvers.
Tasks here wait on `pbqp` stage S0 tasks through cross-area dependencies. `pbqp`
S0 tasks never wait on this area, so the dependencies run one way.

Non-goals:

- Creating `campion-graph`, which the `graph` area owns, or `campion-proof`
  before a family needs it.
- A generic `Solver` trait. Family APIs stay concrete, as ADR 0002 decides.
- Publishing to crates.io or PyPI, a release workflow or macOS CI, until the
  revisit point under "Release" below.
- Conan or pkg-config packages.

## Release (2026-11-23)

The user decided that no release is planned yet. A first release, 0.1.0, can
follow once the `pbqp` area reports its solver done; its timing is not
important. Revisit the scope then: which families and packages it contains,
and whether crates.io, PyPI and the prebuilt C++ archive all ship. Until then
no release tasks exist. The known blockers will need tasks at that point:
internal dependencies are path-only, `campion-cli` depends on
`publish = false` families, and there is no changelog and no wheel workflow.

## Shared geometry (2026-11-30)

The user decided to add `campion-geometry`, a foundation crate beside
`campion-random`, mined from the simplified STR index of the half-checking
propagators code ([note](../_notes/half-checking-propagators.md)). This area
owns it. Its first version is 2-D: points, axis-aligned boxes and line
segments over `i64` and `f64` through a sealed coordinate trait, with exact
predicates, and an immutable R-tree with box and radius queries. Its first
consumer is DBSCAN on 2-D points (`clustering-022`); `campion-tsp` reuses it
when that family starts. Tasks: `structure-024`, `structure-025`.

## Shared solve contract and evidence (decided 2026-12-12 after the external review)

- **Limits, then cancellation.** `structure-027` defines a work unit per
  algorithm behind `Limits::nodes` first; `structure-026` then adds a
  cancellation handle beside `Limits`, which stays small and `Copy`, starting
  with PBQP (`pbqp-136`, `pbqp-130`) and reaching only solvers whose callers
  want control.
- **Parallelism.** Both current designs stay: rayon in a caller-supplied pool,
  and scoped threads with an explicit worker count. ADR 0015 is settled as
  documentation (`structure-028`).
- **Solver ids.** `stable.*`, `project.*` and `machine.*` stay as documented
  ids (`structure-029`). A new id marks a changed algorithm or result
  contract; a changed knob is a configuration, and PBQP's runner owns that
  distinction for its ids.
- **Evidence.** Known benchmark values say whether they are a proven optimum,
  the best known feasible cost or a solver's own regression value. A run
  record marks a cost that is only a summary, and summaries are never reported
  as optima or ranked by primal gap. Family-owned infeasibility evidence waits
  for its first consumer.

## Settled decisions

The user settled these on 2026-11-04.

- **Iris.** The user makes sure Iris is public and released before Campion
  goes up. Do not vendor it or add CI credentials. Iris 0.1.0 is public and on
  crates.io since 2026-11-08, so the family crates depend on the published
  `gecode-iris` instead of the earlier git pin.
- **First solver.** The thin slice uses the `pbqp` brute-force solver. It is
  also the family's oracle, so comparing the two proves nothing. Check it with
  the independent solution checker and fixtures with known optima. Every family
  has an oracle in its crate, so this one stays at its oracle module path
  instead of under `experimental::`, and `algorithms.toml` carries its maturity
  level.
- **First manifest.** Public instances are too large for brute force, and the
  public pbqp-papa samples are SPEC-derived. The first manifest therefore uses
  generated instances. A generated entry records the generator, parameters,
  seed and checksum in place of a source URL.
- **Order.** Benchmarks come before bindings, as the architecture's build order
  now says. Bindings expose only preview algorithms, so the brute-force solver
  must pass the preview gate first: recorded benchmark results, a documentation
  page and a command-line path.
- **C++ baseline.** C++23, matching Iris.

## Testing

Use focused coverage of public behaviour at each boundary:

- Rust: tests in each new crate, and one test that runs the CLI on a small
  instance.
- Python and C++: extend the existing smoke tests to solve an instance and
  compare the result with the Rust result. These bindings test semantics only;
  solver correctness stays in `campion-pbqp`.
- Prebuilt archive: one test builds a small consumer against the unpacked
  archive with no Rust on the path.
- Tier 1 of the architecture's testing tiers runs in ordinary CI. External
  solver cross-checks and benchmarks do not.

## Validation

- Run `just check`, and `just msrv` when a change may affect the minimum
  supported Rust version.
- Run `zdev check structure --format json`.
- For documentation-only tasks, `git diff --check` is sufficient.
