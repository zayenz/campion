+++
schema_version = 1
id = "pbqp-096"
key = "matrix-storage-question"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-049", "pbqp-090", "pbqp-095"]
+++
# Measure whether sparse or structured matrices pay

Parked: no measurement yet shows matrix bandwidth or memory pressure (external review, 2026-12-12). Reconsider when pbqp-095, or another profile at fixed node counts, measures matrix reads as a material share of time or memory as a limit on an instance the track needs.

## Outcome

Whether sparse or structured matrix storage behind the matrix interface would cut memory or time on large-domain and interference-heavy instances is measured, and the brief records the answer.

## Context

D4 in `brief.md` allows sparse and structured storage later behind the same matrix interface if benchmarks warrant it, and D14 lists it in S7. Compiler edges are interference matrices holding only 0 and ∞ ([toulbar2-gap.md](../background/toulbar2-gap.md) §5), and [propagation-and-bounds.md](../background/propagation-and-bounds.md) §4 notes column scans striding by d on large domains. It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Investigation only.

## Done when

- [ ] Memory and the share of time in matrix reads are measured on the compiler track and a large-domain instance.
- [ ] `brief.md` records whether to build it, and the task result proposes a task if so.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
