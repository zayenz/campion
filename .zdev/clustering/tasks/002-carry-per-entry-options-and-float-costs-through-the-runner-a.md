+++
schema_version = 1
id = "clustering-002"
key = "run-options"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Carry per-entry options and float costs through the runner and bench

## Outcome

A manifest entry may carry an `options` table that `campion-bench` uses to build that entry's adapter and that the run record stores, and `campion-bench` runs adapters with `f64` costs and compares them with known values under a documented tolerance.

## Context

Read "Run parameters" in the [brief](../brief.md) and "Benchmarking" in `docs/architecture.md`. Today `campion-bench` builds one adapter per manifest from the solver id (`crates/campion-bench/src/main.rs`), `run_entries` requires `Adapter<Cost = i64>`, `Manifest` and `Entry` deny unknown fields (`crates/campion-bench/src/manifest.rs`), and `Known` compares exact decimals (`crates/campion-bench/src/known.rs`). `campion_runner::RecordedCost` already has an `f64` implementation. Keep the options contract family-agnostic: the bench's per-solver dispatch builds an adapter from the entry's options, each adapter declares the keys it accepts, an unknown key is refused when the manifest loads, before any instance runs, and the record stores the effective options (bump the record version if its schema says so). An `f64` cost rarely equals a decimal string, so define a tolerance for `f64` known values that keeps rounding from being reported as a contradiction, and keep exact comparison for `i64`. A worse `Feasible` heuristic result is quality evidence, not a contradiction, under the existing rules. Test with an adapter defined in the bench's tests; clustering's adapter arrives in `kmeans-command`.

## Boundaries

- Existing manifests and run records keep working unchanged; an entry without `options` behaves as today.
- No clustering code.

## Done when

- [x] An entry's `options` reach the adapter built for it and appear in its run record; an unknown key is refused before any run; every existing committed manifest still loads.
- [x] `run_entries` accepts an `f64`-cost adapter; tests show `f64` results inside and outside the documented tolerance classified correctly under the existing contradiction rules, and `i64` comparisons unchanged.
- [x] The manifest documentation in `crates/campion-bench/src/manifest.rs` and "Benchmarking" in `docs/architecture.md` describe `options` and the `f64` tolerance.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/path-search-dijkstra.toml` to show an existing manifest still runs.

## Result

Bench entries carry a per-entry options table, validated against each adapter before any fetch and recorded as written, and the runner compares f64 costs with known values under a 1e-9 relative tolerance.

Validation:

- just rust exits 0 (fmt, clippy -D warnings, all tests, docs)
- just bench benchmarks/path-search-dijkstra.toml exits 0 with 3 optimal lines, each with options: {} and no contradiction
