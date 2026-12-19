+++
schema_version = 1
id = "linear-002"
key = "elimination-farkas-multipliers"
area = "linear"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Explain a rational inconsistency with checked integer row multipliers on request

## Outcome

After `EliminationWorkspace` reports `NoRationalSolution`, a caller can ask for an explanation: integer multipliers λ over the input rows with λᵀA = 0 and λᵀb ≠ 0, which an independent check confirms against the original sparse rows. Ordinary elimination, including every consistent call, costs no more time or memory than today.

## Context

vallmo's presolve (`.zdev/_notes/integer-linear-elimination.md`) treats either inconsistency as infeasibility and needs no certificate, but an embedding host that wants to explain or verify a contradiction does. The crate docs in `crates/campion-linear/src/lib.rs` (the paragraph beginning "Neither inconsistency carries a certificate", lines 71–76) and the `EliminationWorkspace` row of the table in `docs/conventions.md` record the gap.

Design, decided 2026-12-12 after the external review:

- First run ordinary elimination, unchanged. Only when the caller asks after a contradiction, eliminate again with the row combinations tracked, so a consistent call never pays for tracking. Give the request its own entry point on the workspace (for example a method that takes the same `System`) and warm its buffers only when it is used.
- Return integer multipliers, sparse by input row. Do not require λᵀb = 1: the single row `0 = 2` has no integer multiplier giving 1. The set of rows with nonzero multipliers need not be minimal.
- The working rows are divided by their gcd in `reduce` and `clear_pivot_column` (`crates/campion-linear/src/elimination.rs`). That division cannot simply be applied to an identity block of integer multipliers. Either keep a denominator per working row, or rebuild integer multipliers in a separate certificate pass after the contradiction is found. Choose in the plan.
- Check the result against the original sparse rows with checked wide arithmetic, independently of the elimination code, and expose the check publicly beside the result, as the other workspaces in `docs/conventions.md` do.
- Multipliers grow like the rows and can overflow when the elimination itself did not. Report that as a distinct certificate overflow, so the caller keeps the `NoRationalSolution` answer it already has.
- Memory: tracking a dense multiplier block on the 660 × 750 day-7-shaped system in `tests/running_time.rs` takes 660² extra `i128` entries, about 6.65 MiB, against a recorded release solve of 6 ms (linear-001's result). That cost is acceptable on request only.

## Boundaries

- `NoIntegerSolution` gets no certificate in this task: the per-row divisibility test is incomplete over the integers by design.
- No Bareiss elimination, Hermite normal form or sparse pivot machinery. Revisit those only when overflow or a missed integer contradiction causes a measured problem for a host.
- Keep the reduced rows, outcomes, determinism and no-allocation-once-warmed guarantee of `eliminate` and `EliminationWorkspace::eliminate` unchanged.

## Done when

- [x] A caller can request integer multipliers after `NoRationalSolution`; the public check accepts them when λᵀA = 0 and λᵀb ≠ 0 over the original rows and rejects tampered multipliers.
- [x] A certificate overflow is reported as its own error, distinct from `Overflow` of the elimination, and leaves the `NoRationalSolution` outcome intact.
- [x] Tests cover the single row `0 = 2`, duplicate and contradictory rows, a contradiction reached after gcd divisions, a certificate overflow on a system whose elimination fits, and seeded random inconsistent systems whose multipliers pass the check.
- [x] The allocation test shows that ordinary elimination is unchanged and that a warmed explanation request allocates nothing on a system no larger than before.
- [x] The crate docs in `lib.rs` describe the explanation instead of saying that no inconsistency carries a certificate, and the `EliminationWorkspace` row in `docs/conventions.md` names the multipliers and their check.

## Validation

- `cargo test -p campion-linear --locked`
- `just rust`

## Result

EliminationWorkspace::explain tracks row multipliers alongside the same exact elimination and returns integer multipliers whose combination of the rows reads 0 = nonzero for a rationally inconsistent system; System::check_multipliers confirms them in i128 with checked sums; tracking overflow is a distinct CertificateOverflow that leaves eliminate's outcome intact; warm explanations allocate nothing.

Validation:

- cargo test -p campion-linear --locked; clippy -D warnings; cargo doc -D warnings; just rust; PROPTEST_CASES=20000 release property run; git diff --check; independent verifier PASS.
