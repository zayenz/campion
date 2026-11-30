+++
schema_version = 1
id = "pbqp-121"
key = "heuristic-root-bound"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-023"]
+++
# Report the RN heuristic's root bound

## Outcome

The RN heuristics report `Feasible` with the root bound they already hold, so a heuristic result states its gap.

## Context

Follows the core outcome redesign (`structure-023`). `crates/campion-pbqp/src/heuristic.rs` reports `Feasible { bound: None }`, while `WorkingGraph::constant()` (`working.rs`, "the cost every assignment pays") is a valid lower bound before the first RN step. Decide whether a cheap root AC* pass, as in the exact search, is worth its cost here. Found by the 2026-11-22 dual-bound inventory, for the user's decision that heuristics report gaps.

## Done when

- [x] A heuristic solve reports a bound no larger than its cost and no larger than the brute-force optimum on small generated instances.
- [x] The run record carries it.

## Validation

- `just rust`

## Result

RN and beam RN report Feasible or Unknown with the root bound they already hold: the graph constant just before the first RN step, after R0, RE, RI, RII and RM, plus the instance offset, in the caller's scale; no bound when no RN step runs. No root AC* pass: on generated instances it cost 6-30% of RN time, needs a separate graph copy and gains nothing on regalloc, and pbqp-122 adds the root AC* bound as its own function. The run record, CLI, Python and C++ results carry the bound.

Validation:

- Property tests bound the result by the brute-force optimum and the solution cost for RN and beam (i64, dyadic f64); runner test heuristic_run_after_an_rn_step_records_its_root_bound; just check exit 0; independent verification PASS.
