+++
schema_version = 1
id = "pbqp-094"
key = "incremental-question"
area = "pbqp"
status = "open"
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

- [ ] The record names the consumers and measures re-solve time after single-node and single-edge edits on the compiler track.
- [ ] `brief.md` records whether to build reuse, and the task result proposes a task if so.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
