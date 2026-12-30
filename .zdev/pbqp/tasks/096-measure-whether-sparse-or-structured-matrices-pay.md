+++
schema_version = 1
id = "pbqp-096"
key = "matrix-storage-question"
area = "pbqp"
status = "done"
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

- [x] Memory and the share of time in matrix reads are measured on the compiler track and a large-domain instance.
- [x] `brief.md` records whether to build it, and the task result proposes a task if so.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.

## Result

Matrices stay dense. Distinct matrices that edges use take at most 0.6 MB on a compiler graph, beside up to 109 MB of search state; on instances with real or structured costs the best form saves 0.4 to 1.4 MB. Entry reads take 16-65% of a solve on most instances, but every form must still visit each finite entry because options have their own deltas; no other kernel was timed. A stored transpose would save an estimated 5% at most. No real instance with d above 55 was measured, because the host did not answer. background/matrix-storage.md gives the numbers and the conditions to reopen it.

Validation:

- git diff --check
- zdev check pbqp --format json: ok
- Independent review: byte counts exact; REWORK on the time shares, which missed generic functions; profiles rerun and corrected
- Coordinator recomputed the time table from all 30 retained sample files
