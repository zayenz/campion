+++
schema_version = 1
id = "pbqp-045"
key = "study"
area = "pbqp"
status = "done"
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

- [x] A new mid-sized generated manifest exists, with known optima where brute force or both solvers prove them.
- [x] `toulbar2-gap.md` gains a section with the rerun and the staged comparison, per track and aggregated, with commit, machine and settings; machine-readable results are kept outside tracked code.
- [x] `brief.md` records the chosen default configuration, which may be `pbqp.dfs_bab`, and the answers to open questions 13 and 15.
- [x] The task result names the top per-node costs from a profile of the chosen configuration and proposes any follow-up tasks.

## Validation

- Run `just check` if code changed; otherwise `git diff --check`.
- Run `just bench` for every compared configuration from a clean checkout, and the toulbar2 cross-check on each new manifest.
- Run `zdev check pbqp --format json`.

## Result

Ran the staged S5a study and chose pbqp.dfs_bab_wdeg_edac as the default exact configuration (recorded in brief.md D17). It adds six benchmark-only named configurations (dfs_bab_ratio, dfs_bab_max_degree, dfs_bab_wdeg_fdac, dfs_bab_wdeg_edac, dfs_bab_wdeg_fdac_rii, dfs_bab_wdeg_edac_rii; dispatch only, naming rule on Config::id); benchmarks/pbqp-mid.toml (16 generated instances calibrated by a toulbar2-only rule, 15 known optima, uniform-32-2 infeasible); and benchmarks/pbqp_study.py with just pbqp-study (per-solver derived manifests; D17 rule with tracks weighted equally, and an equal proved score with a PAR2 margin under 1% counted as a tie going to fewer features). Aggregated proved score / PAR2: stage 1 wdeg 0.8585/17.98 (max_degree +0.43%, ratio 0.8236/21.98, dfs_bab 0.8004/24.29); stage 2 wdeg_edac 0.9050/11.58; stage 3 wdeg_edac_rii 0.9050/11.57, a 0.16% margin, so a tie that goes to RII off. Pairwise track: wdeg_edac 42/43 with PAR2 3.06 against dfs_bab 33/43 with 28.47. The compiler track does not discriminate: everything proves 25/30. Q13: RII stays behind its flag (it cuts nodes 19-69% but costs as much in node rate). Q15: compiler edges are 0/inf only, and costs are flat with large interchangeable-value classes; the five unproved instances stay at the root bound under every consistency, so symmetry handling (S5b) and a stronger colouring bound are needed. Per-node cost: wdeg_edac spends 337-481 us/node on CELAR against toulbar2's 24-209; full_support_cost dominates (22-53% self time, no residues), then AC* edge projection and hard propagation. toulbar2-gap.md gains section 5. Proposed follow-ups: residual full supports, cheaper hard propagation (bitset domains), S5b symmetry, a colouring lower bound, and promotion of the default (pbqp-046).

Validation:

- just check, cargo test -p campion-pbqp exact, ruff, ty, git diff --check and zdev check passed
- every stage run had no contradictions; the toulbar2 gap rerun reproduced every section 2 node count
- crosscheck-toulbar2 pbqp-mid.toml: 0 MISMATCH (7 UNPROVEN under dfs_bab); wdeg_edac mid 16/16 ok
- Codex full review recomputed all rankings; one finding (tie comparison <= vs <), fixed; the focused recheck regenerated identical stage summaries
