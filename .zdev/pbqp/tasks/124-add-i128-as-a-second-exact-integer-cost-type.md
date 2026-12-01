+++
schema_version = 1
id = "pbqp-124"
key = "i128-costs"
area = "pbqp"
status = "done"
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

User decisions of 2026-12-01:

- campion-bench takes one `--cost-type` for the whole run. The large full-encoding layout entries go in a new benchmarks/pbqp-layout-i128.toml, and benchmarks/pbqp-layout.toml stays an i64 manifest. Choosing a type per entry waits until a task such as pbqp-126 needs it.
- VAC becomes generic over the cost type in this task, so `dfs_bab_wdeg_vac_root`, `dfs_bab_wdeg_vac` and VACε in `dfs_bab_wdeg_edac_subst` work with i128 as they do with i64.

## Boundaries

- i64 stays the default. Its behaviour, node counts and speed do not change.
- The Python and C++ bindings keep their i64 and f64 dtypes.
- No unsafe.

## Done when

- [x] i128 implements what the exact, heuristic, checker, format and runner paths need, with D2's range check at `i128::MAX`. On small generated instances that both builders accept, completed exact solves agree in status and optimal cost, and every returned assignment passes the checker. Node counts are compared only on named deterministic fixtures whose ordering arithmetic does not saturate (heuristic/selection.rs's `RatioRule` saturates cross-products on purpose). Tests cover `minus_sum` where a partial result overflows.
- [x] A test exercises the shared incumbent's i128 form under concurrent offers. benchmarks/pbqp-gap.toml gives identical node counts for deterministic runs that finish before the limit. Unfinished searches are compared under the same node budget, not by nodes accumulated in a timed run, and timing is measured separately on equal work. i64 results are unchanged.
- [x] The integer readers and writers handle i128 costs. The CLI and campion-bench take an explicit cost-type selector, documented in their help, with i64 as the default. An instance too large for i64 gets the typed range error, which names the selector. The docs list the formats that support i128 and the typed refusals for the rest.
- [x] Proof mode with i128 returns a typed refusal before writing any file.
- [x] The layout generator's large full-encoding entries build and solve under i128, a new benchmarks/pbqp-layout-i128.toml holds them, and the task result reports their status and time.

## Validation

- Run `just check`.
- Run `just bench` on the new pbqp-layout entries and on benchmarks/pbqp-gap.toml from a clean checkout, one run at a time, as the brief's load rule allows.

## Result

i128 is a second exact integer cost type, chosen with --cost-type (CLI solve/convert, campion-bench; i64 default). Cost, builder range check at i128::MAX, PruningTop, GainCost, ExactCost, VAC (generic via IntegerCost; ScaledCostRange refusal), the shared incumbent (SharedCost: AtomicU64 for i64/f64, Mutex<i128> for i128, epoch stays atomic), readers/writers, run records (CostValue::Integer widened, no schema bump) and known costs handle it. Certificates and proofs stay i64: proof logging and write_opb refuse with UncertifiedCosts before writing; .wcsp output refuses beyond i64. runner::CostRangeError names --cost-type i128. New benchmarks/pbqp-layout-i128.toml: layout-17473-full is now optimal in 0.57 s; layout-3153-full optimal in 212 nodes as under i64. i64 nodes, costs and bounds identical to base on pbqp-gap (timed and 145k-node budget), VAC at a 50k budget and pbqp-layout; i64 time within noise (-4.5% to +1.3%), i128 1.1-1.4x i64 (measured under load).

Validation:

- Verifier-3 PASS after verifier-2 FAIL (i128 local-search exchange overflow fixed with a regression test; i128 format docs added); verifier-1 stopped by a provider filter. just check passed in the implementer checkout; fmt, clippy -D warnings, campion-pbqp/core/bench/runner/cli tests, workspace docs, git diff --check, zdev check. Evidence archived under campion-evidence/campion-pbqp-108/pbqp-124.
