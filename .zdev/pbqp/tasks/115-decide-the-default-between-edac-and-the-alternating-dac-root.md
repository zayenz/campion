+++
schema_version = 1
id = "pbqp-115"
key = "promote-alternating-root"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-110"]
+++
# Decide the default between EDAC and the alternating-DAC root on a quiet machine

## Outcome

Either `pbqp.dfs_bab_wdeg_edac_alt` is the default exact solver, or the background records why it is not, on timing runs that meet the brief's load rule.

## Context

pbqp-110 found that toulbar2's stronger EDAC root comes from alternating DAC rounds in its preprocessing, and added them as `pbqp.dfs_bab_wdeg_edac_alt` at preview. On runs at load 540-600 it proved the same instances as `pbqp.dfs_bab_wdeg_edac` on both tracks, with PAR2 equal within noise and 0.63% fewer instructions on instances both proved. The brief's Evaluation rule forbids choosing a default from runs whose one-minute load exceeds the core count, so the promotion is pending; see [toulbar2-gap.md](../background/toulbar2-gap.md) §6, "The default decision", and the brief's "Candidate (pbqp-110)" bullet. `benchmarks/pbqp_study.py` ranks configurations by instances proved, then PAR2 per track averaged with equal weights, treating a margin under 1% as a tie. Run the two ids back to back on the pairwise and compiler manifests only when the load before and after is at or below the core count; repeat otherwise. If no compliant window comes, stop and report rather than relaxing the rule. Promoting it means switching the CLI and Python defaults, the docs and the brief, as pbqp-110's first cycle did and then reverted.

## Boundaries

- Timing runs follow the brief's Evaluation load rule; the rule itself is not changed.
- Existing ids keep their meaning; `pbqp.portfolio` keeps its first worker unless measured separately.

## Done when

- [ ] `toulbar2-gap.md` §6 records both ids' proved sets and PAR2 per track, with the load before and after each run and the commit.
- [ ] If the new id proves no fewer instances and its PAR2 does not rise on the pairwise track, it is the default of the CLI and Python with docs, the C++ headers and the brief updated; otherwise §6 says why not.

## Validation

- Run `just check`.
- Run `just ffi-check` if the bridge changes.
