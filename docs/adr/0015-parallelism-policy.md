# 0015. Parallelism policy

## Status

Accepted, 2026-11-23. Records decisions already taken in two areas; the open
points below are not yet decided.

## Context

Two areas made their own rules for threads, and no record covered the subject.
The clustering brief (`.zdev/clustering/brief.md`, "Parallelism", user
decision 2026-11-12) adds a `parallel` feature that runs k-means assignment and
the matrix construction on rayon. The PBQP brief (`.zdev/pbqp/brief.md`, D12
and D18) plans a portfolio and parallel HBFS with a deterministic mode, now
built on `std::thread::scope` in `campion-pbqp`. Campion is also embedded in
other solvers, and the architecture promises them deterministic results and no
global state
([Embedding in other solvers](../architecture.md#embedding-in-other-solvers)).

## Decision

These rules are shared by both briefs:

- **No global state.** Library code keeps no global mutable state and does not
  own or configure a global thread pool for the caller.
- **Deterministic results are available.** Parallel code has a way to give
  reproducible results: the clustering build gives bit-identical results to
  the serial build, and PBQP has a deterministic mode, required for tests and
  benchmarks, that reproduces results and statistics.
- **Splitting does not depend on scheduling.** Deterministic results come from
  fixed work splitting and combination in a fixed order, not from timing:
  clustering uses chunks of a fixed size, independent of the thread count,
  combined in chunk order; PBQP's deterministic mode uses bulk-synchronous
  rounds merged at a barrier in task order, measures work in nodes rather than
  time, and fixes the bound a task sees when it starts.
- **Randomness is seeded.** Random choices come from a generator seeded by
  the caller, so a run can be reproduced.
- **Tests compare against the reference.** Tests check that parallel or
  deterministic runs reproduce the reference results bit for bit.

PBQP's brief adds rules the clustering brief does not state: solver state is
`Send` (D12), and random choices use a seeded generator per task or path and
results never depend on `HashMap` iteration order (D18). They bind PBQP only;
whether they apply to all Campion code is the first open point below.

Open points, where the briefs differ, for the user to decide:

- **Whether PBQP's extra rules are general.** Whether `Send` solver state, a
  generator per task or path, and independence from `HashMap` order become
  rules for all Campion code.
- **Whether parallelism is opt-in at build time.** Clustering puts it behind a
  `parallel` Cargo feature, off by default. PBQP has no feature: its parallel
  solvers are always built and chosen at run time as registry entries.
- **Thread source.** Clustering uses rayon, and so the caller's or rayon's
  global pool. PBQP spawns its own scoped threads with `std::thread::scope`
  for a solve.
- **Thread count.** Clustering leaves it to rayon. PBQP takes an explicit
  thread count in the solver configuration.
- **Whether every parallel run is deterministic.** Clustering's parallel
  build is always bit-identical to the serial one. PBQP keeps its fastest
  parallel modes nondeterministic, with determinism only in the separate
  deterministic mode.

## Consequences

New parallel code follows the shared rules and the architecture's embedding
promises. Until the open points are decided, a new family may follow either
brief's position on each, and should say which.

## Alternatives considered

None were weighed here; this record writes down existing decisions.

## Condition to revisit

When the user decides an open point, or a third family adds parallel code that
fits neither position.
