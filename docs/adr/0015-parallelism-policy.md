# 0015. Parallelism policy

## Status

Accepted, 2026-11-23. Records rules shared by clustering and PBQP; the open
points below are not yet decided.

## Context

Two families added parallel execution with different designs:

- `campion-clustering` puts parallel k-means assignment and distance-matrix
  construction behind an opt-in `parallel` Cargo feature using rayon.
- `campion-pbqp` builds parallel hybrid best-first search and portfolios
  unconditionally on `std::thread::scope`, with a separate deterministic mode.

Campion is also embedded in other solvers, which require deterministic results
and no global mutable state
([Embedding in other solvers](../conventions.md#embedding-in-other-solvers)).

## Decision

These rules apply to all parallel code in Campion:

- **No global state.** Library code keeps no global mutable state and does not
  own or configure a global thread pool for the caller.
- **Deterministic results are available.** Parallel code provides a reproducible
  path: clustering's parallel build is bit-identical to its serial build, and
  PBQP provides a deterministic mode for tests and benchmarks that reproduces
  results and statistics.
- **Splitting does not depend on scheduling.** Determinism comes from fixed work
  splitting and fixed-order combination rather than timing: clustering splits
  into fixed-size chunks independent of thread count and combines them in chunk
  order; PBQP's deterministic mode runs bulk-synchronous rounds merged at a
  barrier in task order, measures work in nodes rather than time, and fixes the
  bound a task sees at start.
- **Randomness is seeded.** Random choices come from a caller-seeded generator.
- **Tests compare against the reference.** Tests verify that parallel or
  deterministic runs match reference results bit for bit.

PBQP currently enforces two additional rules: solver state is `Send`, and random
choices use a seeded generator per task or path with no dependence on `HashMap`
iteration order. Whether those apply across all families is open below.

### Open points

- **Generalising PBQP's extra rules:** whether `Send` solver state,
  per-task/path RNG seeding, and `HashMap`-order independence become workspace
  rules.
- **Build-time opt-in:** clustering gates parallelism behind an off-by-default
  `parallel` Cargo feature; PBQP always builds its parallel solvers and selects
  them at run time.
- **Thread source:** clustering uses rayon (the caller's or rayon's global
  pool); PBQP spawns scoped threads with `std::thread::scope`.
- **Thread count:** clustering delegates thread count to rayon; PBQP takes an
  explicit thread count in solver settings.
- **Default determinism:** clustering's parallel build is always bit-identical
  to serial; PBQP's fastest parallel modes are nondeterministic, with
  determinism kept as a separate mode.

## Consequences

New parallel code follows the shared rules and the embedding contract. Until the
open points are settled, a family may follow either clustering's or PBQP's
position on each point and document which it chose.

## Alternatives considered

None were weighed here; this record codifies existing practice in two families.

## Condition to revisit

When the open points are decided, or when a third family adds parallel code that
fits neither pattern.
