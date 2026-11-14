+++
schema_version = 1
id = "pbqp-110"
key = "edac-root-parity"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "search"
blocked_by = []
+++
# Explain why toulbar2's EDAC root is stronger

## Outcome

The reason toulbar2's EDAC removes more options and reaches a higher root bound than Campion's is recorded, with a fix or a measured no-go.

## Context

The "Adjacent algorithms" section of `brief.md` records from the persistency study that toulbar2's plain EDAC removes options beyond Campion's root (27% on one instance) and that its bound is higher on every instance with a nonzero bound except warehouse. Both solvers claim the same consistency, so the difference is in order or scheduling. Suspects: Campion runs existential repairs only after the FDAC fixpoint, and its DAC order is plain node id (`crates/campion-pbqp/src/exact.rs`, the EDAC configuration). Measure on the instances of [persistency-measure.md](../background/persistency-measure.md) §2. EDAC fixpoints are not unique, so a different order may change bounds in both directions. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] A background section states, per study instance, Campion's and toulbar2's root bound and removed options, and the cause of the difference found by experiment.
- [x] If a change closes the difference without raising PAR2 on the pairwise track, it is the default and its figures are recorded; otherwise the section says why not.

## Validation

- Run `just check`.
- Run `just crosscheck-toulbar2`.

## Result

Cause: toulbar2's Solver::preprocessing always reruns root propagation in reversed then original DAC order while a round raises the bound by more than 0.5 percent; the rest is EDAC order dependence (Campion's single pass is 0.04-4.9 percent below toulbar2's first pass on 12 of 14 study instances). Added RootDac::Alternating at the DFS root as pbqp.dfs_bab_wdeg_edac_alt and pbqp.dfs_bab_wdeg_fdac_alt at preview; existing ids are unchanged. The new root equals or passes toulbar2 on 6 of 14 nonzero-bound instances and is at most 1.6 percent below on the rest. Under load 540-600 it proved the same instances on both tracks with PAR2 equal within noise and 0.63 percent fewer instructions, but the brief's load rule was not met, so it is not the default; section 6 of toulbar2-gap.md says why and records the evidence.

Validation:

- Identity sweep against the base (112 records) and proof cmp (146 files) matched; crosscheck-toulbar2 on both new manifests 0 mismatches (3 runs timed out under load); VeriPB accepted all 13 edac_alt proofs; just check and just ffi-check pass on the combined tree. Verifier FAIL on the default promotion (load rule) and Ruff format, corrected, then re-check PASS.
