+++
schema_version = 1
id = "pbqp-045"
key = "study"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "bounds"
blocked_by = ["pbqp-039", "pbqp-041", "pbqp-044"]
+++
# Measure orderings, consistencies and RII on mid-sized and compiler instances

## Outcome

A recorded, staged measurement picks the default exact configuration (ordering, consistency and RII) under the brief's selection rule, answers open questions 13 and 15, profiles per-node cost, and reruns the gap study.

## Context

S5a in `brief.md` requires the default to be chosen by measurement on both tracks, by the rule recorded in D17 (BAB integration): instances proved, then PAR2 at 60 s, computed per track and averaged with the tracks weighted equally, ties to fewer non-default features. Open questions 13 (RII during search) and 15 (symmetry in flat-cost register allocation) wait for mid-sized and compiler instances, and per-node cost is the remaining 1.3–4× factor against toulbar2 ([toulbar2-gap.md](../background/toulbar2-gap.md) §3). The pairwise track is the gap manifest from the gap-harness task plus `benchmarks/pbqp-dfs-bab.toml` and a new mid-sized generated manifest between those instances and regalloc-60-1; the compiler track is `benchmarks/pbqp-compiler.toml`.

Run three stages, keeping branching, value ordering, seeding, instances and limits fixed:
1. LLVM, Ratio, MaxDegree and dom/wdeg with last-conflict, all under AC*.
2. FDAC and EDAC, each with LLVM and with the best ordering from stage 1.
3. RII off and on for the finalists of stage 2.

## Boundaries

- List the concrete candidate configurations and their benchmark ids before running. Solver changes are limited to named configurations and runner and bench dispatch; a combination that needs new solver behaviour becomes a derived task.
- Rerun the gap study with the instances and toulbar2 settings of `toulbar2-gap.md` §1, using the gap-harness script.

## Done when

- [ ] A new mid-sized generated manifest exists, with known optima where brute force or both solvers prove them.
- [ ] `toulbar2-gap.md` gains a section with the rerun and the staged comparison, per track and aggregated, with commit, machine and settings; machine-readable results are kept outside tracked code.
- [ ] `brief.md` records the chosen default configuration, which may be `pbqp.dfs_bab`, and the answers to open questions 13 and 15.
- [ ] The task result names the top per-node costs from a profile of the chosen configuration and proposes any follow-up tasks.

## Validation

- Run `just check` if code changed; otherwise `git diff --check`.
- Run `just bench` for every compared configuration from a clean checkout, and the toulbar2 cross-check on each new manifest.
- Run `zdev check pbqp --format json`.
