+++
schema_version = 1
id = "clustering-001"
key = "lloyd"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-clustering with Lloyd's k-means

## Outcome

A new family crate clusters `f32` or `f64` points with k-means: random, k-means++ or greedy k-means++ seeding followed by Lloyd's algorithm, checked by an independent partition-SSE checker and a brute-force partition oracle.

## Context

This is the crate's library tracer. Read the [brief](../brief.md) in full, then `docs/architecture.md` ("Family crates", "Testing"). Copy the crate shape of `crates/campion-path-search` (Cargo features, the dev-dependency that turns features on for tests, a `brute_force` module). Settled in the brief and applied here: the sealed coordinate trait for `f32`/`f64`; `Points<T>` validation; f64 accumulation; the partition-SSE cost; the empty-cluster rule; the stopping rule; the in-crate seeded generator; "Limits" (honour `Limits.time`, iteration cap in the configuration); statuses (`Optimal` for the oracle, `Feasible` for Lloyd); "Placement and maturity". Two later needs shape this task's design: (1) assignment and per-cluster sums go through one kernel with the fixed-size, chunk-order reduction described under "Parallelism", run serially here, so that `parallel` changes scheduling only and later k-means algorithms share it; (2) solver entry points accept validated borrowed row-major coordinates as well as owned `Points` ("Zero-copy input"). Generators go behind `generators`, following `crates/campion-graph/src/generators.rs` and the `campion-testkit` seed conventions: Gaussian mixtures, uniform points and one-dimensional points. The checker implements `campion_core::SolutionChecker`. Add the crate to the workspace members with `publish = false`. The command, formats, runner adapter and registry entries belong to `kmeans-command`. Finite coordinates can still overflow distance arithmetic or the reported f64 SSE (`campion_core::Solution::new` refuses non-finite costs); solvers then return a typed numeric-range error, documented apart from invalid-coordinate errors, and never panic or report `Infeasible`.

## Boundaries

- No file formats, runner adapter, command, manifest or registry entry.
- Only Lloyd; other k-means algorithms have their own tasks.

## Done when

- [x] Lloyd's result is accepted by the checker and is never below the oracle's optimum on small generated instances, in `f32` and `f64`; on well-separated Gaussian mixtures it reaches the oracle's optimum.
- [x] The checker recomputes partition SSE from labels and points alone and rejects a wrong cost, a label out of range and a wrong number of labels.
- [x] The oracle enumerates partitions into exactly k non-empty clusters; a test checks its optimum against a hand-computed instance, and a property test shows that permuting the points leaves its optimum unchanged.
- [x] Every seeding method deterministically selects k distinct point indices for a seed; duplicate and all-identical coordinates work, including the zero-total-weight case in k-means++ and greedy k-means++; and k-means++ picks far points more often than near ones in a test over many seeds.
- [x] Empty-cluster repair follows the brief's farthest-point rule, keeps already non-empty clusters non-empty, and breaks ties deterministically as documented; constructed duplicate and all-identical inputs with k > 1 terminate without an iteration cap and return valid clusterings.
- [x] An iteration cap and an already-expired time limit each stop Lloyd with a checker-accepted `Feasible` clustering.
- [x] `Points` and the borrowed view reject NaN, infinite coordinates, n = 0, d = 0, a buffer length that is not n·d, and k = 0 or k > n, with typed errors; a solve from a borrowed buffer gives the same result as from owned `Points`.
- [x] Extreme finite inputs in both coordinate types either give a finite, checker-accepted result or a typed numeric-range error without panic, exercising overflow in squared distances and in the reported SSE.

## Validation

- Run `just rust`.

## Result

Added campion-clustering with validated points, a Lloyd k-means solver using uniform, k-means++ and greedy k-means++ seeding with deterministic empty-cluster repair, an f64 SSE checker, an exhaustive oracle and generators behind a feature

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests and doctests, rustdoc -D warnings)
- git diff --check clean
- Independent verification against snapshot W414b0909d8f63dab passed
