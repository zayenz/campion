# 0015. Parallelism policy

## Status

Accepted, 2026-11-23. Settled 2026-12-12: the shared invariants are workspace
rules and both existing designs are accepted.

## Context

Two families added parallel execution with different designs:

- `campion-clustering` puts parallel k-means assignment and distance-matrix
  construction behind an opt-in `parallel` Cargo feature using rayon. Its
  parallel build is bit-identical to its serial build.
- `campion-pbqp` builds parallel hybrid best-first search and portfolios
  unconditionally on `std::thread::scope`, takes an explicit thread count in
  `Inputs::threads`, and offers a separate deterministic mode.

Campion is also embedded in other solvers, which require deterministic results
and no global mutable state
([Embedding in other solvers](../conventions.md#embedding-in-other-solvers)).

## Decision

These rules apply to all parallel code in Campion:

- **No global state.** Library code keeps no global mutable state and never
  configures a global thread pool.
- **Solver state is `Send`.** Any solver state that crosses a thread boundary
  implements `Send`.
- **Randomness is seeded per task.** Random choices come from a generator seeded
  per logical task or search path, derived from the caller's seed.
- **Iteration order is deterministic.** Where output order matters, code does
  not depend on `HashMap` iteration order or on thread scheduling. Determinism
  comes from fixed work splitting and fixed-order combination: clustering
  splits into fixed-size chunks independent of thread count and combines them
  in chunk order; PBQP's deterministic mode runs bulk-synchronous rounds merged
  at a barrier in task order, measures work in nodes rather than time, and
  fixes the bound a task sees at start.
- **A reproducible path exists and the mode is recorded.** Every parallel solver
  offers a path that reproduces its results, and the selected mode is recorded
  with the result. Tests compare that path against reference results bit for
  bit.

Two designs are accepted:

- **Rayon for data-parallel work.** Code runs in the rayon pool the caller
  supplies; the library never builds or configures the global pool.
- **Scoped threads for searches.** Code spawns workers with
  `std::thread::scope` and takes an explicit worker count from the caller.

Each family decides whether parallelism is a build-time opt-in and whether its
default parallel mode is deterministic. Clustering's feature-gated,
bit-identical build and PBQP's run-time modes with a separate deterministic mode
both conform. The rules do not require identical wall time or scheduler
statistics across modes.

## Consequences

New parallel code follows the shared rules and the embedding contract, uses one
of the two accepted designs, and documents its build-time opt-in and default
determinism. A parallel row loop in network analysis, for example, fits the
rayon design and needs no new decision. Clustering and PBQP need no code
changes.

## Alternatives considered

- **One design for all families.** Moving PBQP to rayon or clustering to scoped
  threads would rewrite working code without fixing a known problem.

## Condition to revisit

When a third family adds parallel code that fits neither accepted design.
