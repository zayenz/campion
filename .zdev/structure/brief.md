# Campion structure

[docs/architecture.md](../../docs/architecture.md) and the records in
[docs/adr/](../../docs/adr/README.md) are authoritative for the crate layers,
feature names, binding design, maturity levels and testing tiers. Read the
section that applies before planning a task. This brief records only how the
work is ordered and divided.

## Objective

Carry out steps 1 to 3 of the architecture's
[build order](../../docs/architecture.md#build-order). Step 4, stronger PBQP
solvers, belongs to the `pbqp` area.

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
- Publishing to crates.io or PyPI, a release workflow or macOS CI. Nothing is
  released yet, and crates.io publication waits for Iris to be published.
- Conan or pkg-config packages.

## Settled decisions

The user settled these on 2026-11-04.

- **Iris.** The user makes sure Iris is public and released before Campion
  goes up. Until then, depend on `gecode-iris` through a git dependency pinned
  to a revision of `Gecode/iris`, and do not vendor it or add CI credentials.
  GitHub CI cannot fetch the private repository, so it fails from the task that
  adds Iris until Iris is public. Local `just check` remains the gate.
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
