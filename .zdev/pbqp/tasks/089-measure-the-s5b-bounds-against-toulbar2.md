+++
schema_version = 1
id = "pbqp-089"
key = "s5b-study"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-080", "pbqp-083", "pbqp-084", "pbqp-085", "pbqp-086", "pbqp-087", "pbqp-088", "pbqp-099", "pbqp-100", "pbqp-101", "pbqp-102", "pbqp-132", "pbqp-133", "pbqp-134", "pbqp-137"]
+++
# Measure the S5b bounds against toulbar2

## Outcome

A recorded comparison of the S5b features against the current default and toulbar2 on both tracks measures the gap closure and chooses the configuration to promote.

## Context

The S5b exit criterion in D14 of `brief.md` is measured gap closure against toulbar2 on the pairwise track. Use the D17 selection rule and the gap study's toulbar2 settings ([toulbar2-gap.md](../background/toulbar2-gap.md) §1). Before marking symmetry-question or colour-bound-question complete, the coordinator imports the implementation follow-up it proposed, if accepted, and adds it as a blocker of this task; an investigation that ended with an evidenced decision not to implement adds none. Extend the study script's configuration metadata with the S5b ids and record option values such as K, ε, depth limit and beam width beside each row. Read the [search slice](../slices/search.md). It also evaluates the 2026-11-11 additions pbqp-099 (QPBO root), pbqp-100 (LAP clique bound), pbqp-101 (substitution pruning) and pbqp-102 (bucket elimination); a task closed on a no-go from its gate counts as evaluated. From 2026-11-23 it also ranks decomposition during search, `pbqp.dfs_bab_wdeg_edac_dds` (pbqp-132), and register symmetry during DFS, `pbqp.dfs_bab_wdeg_edac_sym` (pbqp-134, from symmetry-question), and takes pbqp-133's re-evaluation of RII at the root, RII during search and VAC as default candidates; with the generated layout track as a third equally weighted track (brief, ranking rule), it alone decides promotion.

## Boundaries

- List the candidates and their ids before running.
- Solver changes are limited to named configurations and their dispatch.

## Done when

- [ ] `pbqp_study.py` summarises every S5b id with its option values, and its ranking-key test covers them.
- [ ] toulbar2-gap.md gains a section with the comparison per track and the rerun gap study, with commit, machine and settings.
- [ ] `brief.md` records the S5b result and the configuration chosen for promotion, which may be the current default.

## Validation

- Run `just check` and the ranking-key test.
- Run the study from a clean checkout, on the M1 Max with one run at a time, and `zdev check pbqp --format json`.
