+++
schema_version = 1
id = "pbqp-001"
key = "core-vocabulary"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Add the cost and solving vocabulary to campion-core

## Outcome

`campion-core` provides the `Cost` trait for `i64` and `f64`, the solve outcome and status types, limits, statistics, and the solution-checking trait.

## Context

`crates/campion-core/src/lib.rs` holds only the placeholder `version()`. Read "Thin shared core" and the `campion-core` section of `docs/architecture.md`, then D2 and D3 in `.zdev/pbqp/brief.md`. D2 states the numeric rules to implement.

## Boundaries

- Add only vocabulary that the architecture assigns to the core. PBQP types stay out.
- Keep `version()` working, because the Python and C++ smoke tests call it.

## Done when

- [x] `Cost` is implemented for `i64` and `f64` with saturating addition with infinity, subtraction where infinity minus a finite cost stays infinity, comparison, zero and infinity.
- [x] Tests cover overflow at the sentinel and infinity arithmetic for both cost types.
- [x] Solve status covers optimal, feasible, infeasible and unknown, and an infeasible outcome cannot carry a cost.
- [x] The `i64` infinity sentinel is the value D2 states, and `f64` uses IEEE infinity.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the Cost trait for i64 and f64 and the solve outcome, limits, statistics and solution-checking vocabulary to campion-core. Independently verified.

Validation:

- just check passed
- just msrv passed
