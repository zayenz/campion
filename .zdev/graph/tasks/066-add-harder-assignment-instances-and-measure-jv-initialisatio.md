+++
schema_version = 1
id = "graph-066"
key = "lap-initialisation"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-064"]
+++
# Add harder assignment instances and measure JV initialisation

## Outcome

The assignment manifest has harder cost classes, and Jonker-Volgenant initialisation is part of the solver only if it measures faster on them.

## Context

A3 in the [roadmap note](../../_notes/roadmap-2026-11.md), section 2. The solver has no initialisation phase ("The algorithm" in `assignment.rs`). Add classes that stress it: a low cost range with many ties, geometric costs from points in the plane, and McGeoch's products of the form C*i*j. Each needs a generator and a manifest source in `crates/campion-bench/src/manifest.rs`, and entries in `benchmarks/graph-assignment.toml`, because a manifest names one solver. Then add JV's column reduction, reduction transfer and augmenting row reduction behind the workspace API, and compare both variants from one checkout with divan or `just bench`. Before measuring, write the protocol on the page: sizes, repetitions, the timing statistic (median) and the acceptance threshold (for example at least 10% faster on the new classes and at most 3% slower on the old ones). Keep JV only if it meets that threshold; otherwise remove it. Record the measurements and the decision on `docs/algorithms/graph-assignment.md` as a comparison; the clean-commit figures belong to `promote-assignment`.

## Done when

- [x] The manifest has entries of rising size for each new class, with optima from the oracle or the solver's own result accepted by its checker, and `just crosscheck` agrees with SciPy on them.
- [x] The page records the JV measurements and the decision, and the code holds only the chosen variant.
- [x] The assignment tests, the differential and allocation tests from `assignment-workspace`, and the forced-pair tests if present, pass with the chosen variant.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-assignment.toml` on both variants; a dirty-checkout warning is expected here.
- Run `just crosscheck`.

## Result

Added low-range-tie, geometric and McGeoch product assignment cost classes with generators, manifest sources and entries of rising size, measured Jonker-Volgenant initialisation against a written protocol, and kept it in the solver because it met the threshold.

Validation:

- just rust: fmt, workspace clippy and all test binaries for touched crates passed (run in parts on a loaded machine), plus cargo doc with -D warnings
- just bench benchmarks/graph-assignment.toml: all 12 entries optimal at their known optimum
- just crosscheck: agreed with SciPy on all 12 assignment entries
