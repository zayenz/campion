+++
schema_version = 1
id = "pbqp-110"
key = "edac-root-parity"
area = "pbqp"
status = "open"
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

- [ ] A background section states, per study instance, Campion's and toulbar2's root bound and removed options, and the cause of the difference found by experiment.
- [ ] If a change closes the difference without raising PAR2 on the pairwise track, it is the default and its figures are recorded; otherwise the section says why not.

## Validation

- Run `just check`.
- Run `just crosscheck-toulbar2`.
