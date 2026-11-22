+++
schema_version = 1
id = "pbqp-121"
key = "heuristic-root-bound"
area = "pbqp"
status = "open"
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

- [ ] A heuristic solve reports a bound no larger than its cost and no larger than the brute-force optimum on small generated instances.
- [ ] The run record carries it.

## Validation

- `just rust`
