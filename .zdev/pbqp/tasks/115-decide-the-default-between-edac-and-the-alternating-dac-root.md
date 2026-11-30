+++
schema_version = 1
id = "pbqp-115"
key = "promote-alternating-root"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-110"]
+++
# Decide the default between EDAC and the alternating-DAC root

## Outcome

Either `pbqp.dfs_bab_wdeg_edac_alt` is the default exact solver, or the background records why it is not, on timing runs that meet the brief's load rule.

## Context

pbqp-110 found that toulbar2's stronger EDAC root comes from alternating DAC rounds in its preprocessing, and added them as `pbqp.dfs_bab_wdeg_edac_alt` at preview. On runs at load 540-600 it proved the same instances as `pbqp.dfs_bab_wdeg_edac` on both tracks, with PAR2 equal within noise and 0.63% fewer instructions on instances both proved. The brief's Evaluation rule then forbade choosing a default from runs whose one-minute load exceeded the core count, so the promotion is pending; see [toulbar2-gap.md](../background/toulbar2-gap.md) §6, "The default decision", and the brief's "Candidate (pbqp-110)" bullet. `benchmarks/pbqp_study.py` ranks configurations by instances proved, then PAR2 per track averaged with equal weights, treating a margin under 1% as a tie. Run the two ids back to back on the pairwise and compiler manifests recording the load before and after as the brief's Evaluation rule (relaxed by the user on 2026-11-22) requires. Promoting it means switching the CLI and Python defaults, the docs and the brief, as pbqp-110's first cycle did and then reverted.

## Boundaries

- Timing runs follow the brief's Evaluation load rule; the rule itself is not changed.
- Existing ids keep their meaning; `pbqp.portfolio` keeps its first worker unless measured separately.

## Done when

- [x] `toulbar2-gap.md` §6 records both ids' proved sets and PAR2 per track, with the load before and after each run and the commit.
- [x] If the new id proves no fewer instances and its PAR2 does not rise on the pairwise track, it is the default of the CLI and Python with docs, the C++ headers and the brief updated; otherwise §6 says why not.

## Validation

- Run `just check`.
- Run `just ffi-check` if the bridge changes.

## Result

Kept pbqp.dfs_bab_wdeg_edac as the default exact solver. Over three interleaved rounds at 68a5258 both ids prove 43/43 pairwise and 25/30 compiler instances, but pbqp.dfs_bab_wdeg_edac_alt's median pairwise PAR2 is 1.07% higher (0.5337 s against 0.5281 s; per round +1.05%, +1.07%, -0.26%), and it retires 1.04% more instructions on the pairwise track (1.63% on CELAR6-SUB1). The brief's two-track selector ties them and picks EDAC on fewer features. Recorded in toulbar2-gap.md §6 and the brief; docs and comments no longer call alt a pending candidate. Measured under load except round 2's pairwise alt figure.

Validation:

- Three alternating rounds over pbqp-gap, pbqp-dfs-bab, pbqp-mid and pbqp-compiler with 60 s limits, load recorded per run; independent verifier recomputed PAR2, proved sets, nodes, bounds and instructions from 438 records (PASS on second review); git diff --check, zdev check, cargo doc -D warnings --features proof, just check.
