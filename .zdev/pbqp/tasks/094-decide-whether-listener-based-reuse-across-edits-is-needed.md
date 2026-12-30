+++
schema_version = 1
id = "pbqp-094"
key = "incremental-question"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-090", "pbqp-095"]
+++
# Decide whether listener-based reuse across edits is needed

Parked: no consumer has asked for reuse across edits, and the hard-track diagnosis comes first (external review, 2026-12-12). Reconsider when pbqp-095 is done and a caller, such as a vallmo propagator or a compiler integration, names an edit-and-resolve workload.

## Outcome

Whether a change journal and listener-based reuse of reductions and bounds across graph edits would serve a concrete consumer is answered, with a measured cost of re-solving after typical edits.

## Context

D7 in `brief.md` defers a change journal and LLVM-style listeners to S7; today callers edit through the builder and each solve reads an immutable instance. Possible consumers are vallmo propagators (`docs/architecture.md`, Embedding in other solvers) and compiler use. It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Investigation only.

## Done when

- [x] The record names the consumers and measures re-solve time after single-node and single-edge edits on the compiler track.
- [x] `brief.md` records whether to build reuse, and the task result proposes a task if so.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.

## Result

Measured re-solve cost after 230 seeded single-node and single-edge edits on 16 compiler graphs: a cold re-solve costs as much as the first solve, 0.93 ms in the median, and passing the old optimum as warm start leaves 0.30 of it on the 169 edits that keep it feasible. No caller has asked for reuse, so it is not built; brief D7 and background/reuse-across-edits.md give the measurement and the condition to reopen.

Validation:

- git diff --check
- zdev check pbqp --format json: ok
- Independent review: REWORK on wording only, corrected; analysis recomputed from the raw records
