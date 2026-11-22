+++
schema_version = 1
id = "pbqp-124"
key = "i128-costs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
blocked_by = ["pbqp-123"]
+++
# Add i128 as a second exact integer cost type

## Outcome

`i128` is a second exact integer cost type for PBQP, chosen explicitly. Instance construction, the checker, the integer readers and writers, the exact solvers (sequential, parallel and portfolio), the heuristics, run records, the CLI and campion-bench all work with it. Instances whose folded costs exceed i64 therefore solve exactly. Proof mode refuses i128 until the i128-proofs task.

## Context

Brief D2 records the user's decisions of 2026-11-22: i128 alongside i64, an explicit selector with i64 as the default and no automatic promotion, and certification only after its proof task. The motivating instances come from the layout generator; see the layout-generator task.

Implementing `Cost` is not enough:

- `campion_core::Cost` (crates/campion-core/src/cost.rs). `minus_sum` gives exact whole-result semantics, even where a partial subtraction overflows but the final result fits. See `minus_sum_wide` and its tests, and keep the same contract for i128.
- `PruningTop` (crates/campion-pbqp/src/propagation.rs) and the `ExactCost` seal (exact.rs), including `ExactCost::to_f64`, which DFS uses for its relative bound-improvement rule.
- `AtomicCost` (search/incumbent.rs) stores the shared incumbent's cost as one `u64` word, and Rust has no stable 128-bit atomics. The incumbent's storage contract needs another design for i128, such as a lock or a seqlock. D12 describes the incumbent.
- `FileCost` and `Conversion` (formats/cost.rs). `Conversion::to_integer` returns `i64`, and the scale setter is i64-specific.
- crates/campion-bench/src/known.rs, which stores known-cost mantissas as i64.
- `RecordedCost` (crates/campion-runner/src/record.rs). Follow its schema-version rule. If structure-023's record redesign has landed, build on it.

`HalvableCost` has no PBQP consumer and is not needed.

## Boundaries

- i64 stays the default. Its behaviour, node counts and speed do not change.
- The Python and C++ bindings keep their i64 and f64 dtypes.
- No unsafe.

## Done when

- [ ] i128 implements what the exact, heuristic, checker, format and runner paths need, with D2's range check at `i128::MAX`. On small generated instances that both builders accept, completed exact solves agree in status and optimal cost, and every returned assignment passes the checker. Node counts are compared only on named deterministic fixtures whose ordering arithmetic does not saturate (heuristic/selection.rs's `RatioRule` saturates cross-products on purpose). Tests cover `minus_sum` where a partial result overflows.
- [ ] A test exercises the shared incumbent's i128 form under concurrent offers. benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work. i64 results are unchanged.
- [ ] The integer readers and writers handle i128 costs. The CLI and campion-bench take an explicit cost-type selector, documented in their help, with i64 as the default. An instance too large for i64 gets the typed range error, which names the selector. The docs list the formats that support i128 and the typed refusals for the rest.
- [ ] Proof mode with i128 returns a typed refusal before writing any file.
- [ ] The layout generator's large full-encoding entries build and solve under i128, benchmarks/pbqp-layout.toml gains them, and the task result reports their status and time.

## Validation

- Run `just check`.
- Run `just bench` on the new pbqp-layout entries and on benchmarks/pbqp-gap.toml from a clean checkout, one run at a time, as the brief's load rule allows.
