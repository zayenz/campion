+++
schema_version = 1
id = "pbqp-119"
key = "minus-sum-debug-assert"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "perf"
blocked_by = ["pbqp-118"]
+++
# Check minus_sum's finite subtrahends only in debug builds

## Outcome

The i64 `Cost::minus_sum` checks that both subtrahends are finite with `debug_assert!`, its documentation states that finiteness as a precondition, and a search node costs fewer instructions on the pairwise track, with node counts and proofs unchanged.

## Context

pbqp-118's after-profile, in its subsection of [toulbar2-gap.md](../background/toulbar2-gap.md), puts the per-entry reparametrised cost (`cost` plus `overflowing_sub`) at 11.9% of self time. The i64 override of `Cost::minus_sum` in `crates/campion-core/src/cost.rs` starts with a release `assert!` that neither subtrahend is infinity, so every matrix entry read pays a compare and a branch. In Campion the subtrahends are the reparametrisation terms Δ, which are finite by construction. On 2026-11-15 the user approved relaxing this one assert to a `debug_assert!`, which changes campion-core's panic contract for that method: a release caller that passes infinity gets a saturated value instead of a panic. `Cost::minus` and the provided `minus_sum` keep their asserts. The user also decided to keep the default `[profile.release]`, so measure on it; pbqp-118 found that edits can flip the 16-codegen-unit partition by 2-7%, so a one-codegen-unit build set by environment variable may serve as a diagnostic, not as the keep rule. Follow the method of pbqp-117 and pbqp-118: a base build from a clean worktree, instructions retired per node from node limits N and 2N (median of three), a node-limited identity sweep and a proof cmp. Read the [perf slice](../slices/perf.md).

## Boundaries

- Only the i64 `minus_sum` assert changes; `Cost::minus`, the provided `minus_sum` and the f64 implementation keep their release checks.
- No change to `[profile.release]`.
- No change to any result; no unsafe code.

## Done when

- [x] The i64 `minus_sum` uses `debug_assert!` for finite subtrahends, its `# Panics` documentation becomes a stated precondition with the debug-only check, and any test that expects the panic runs only with debug assertions.
- [x] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [x] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, the user's decision, and the after-profile's next target; if the change does not pay, it says so and the assert is restored.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.

## Result

i64 Cost::minus_sum checks finite subtrahends only in debug builds; precondition documented, panic test gated on debug assertions. Default profile instructions per node: CELAR6-SUB1 -2.6%, cap131 -2.7%, regalloc-30-1 -1.4%, dfs_bab -0.7%; one-codegen-unit diagnostic -5.2/-11.7/-4.5/-3.7% shows the gain is real. Search, sweep and proofs identical to the base.

Validation:

- just check passed; identity: 48/48 series pairs, 152/152 sweep records, 172 proof files byte-identical (rerun with retained binaries gave the same); verifier PASS on snapshot W0368cdbb15d7040e.
