+++
schema_version = 1
id = "pbqp-095"
key = "root-lp-question"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-081", "pbqp-090"]
+++
# Measure TRW-S or LP bounds at the root

## Outcome

Whether a TRW-S or LP warm start written into the Δ state at the root raises the bound beyond VAC enough to pay is measured, and the brief records the answer.

## Context

D16 in `brief.md` keeps message passing out of search but allows TRW-S, MPLP or an LP to write a warm start into the same state at the root (S7), and [propagation-and-bounds.md](../background/propagation-and-bounds.md) §3 explains the fractional Δ, the scaling it needs and toulbar2's preprocessing-only use. It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Investigation only; no commercial solver (Boundaries in `brief.md`).

## Done when

- [ ] Root bounds and times from a prototype are compared with root VAC (`pbqp.dfs_bab_wdeg_vac_root`) on the pairwise and compiler tracks.
- [ ] `brief.md` records whether to build it, and the task result proposes a task if so.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
