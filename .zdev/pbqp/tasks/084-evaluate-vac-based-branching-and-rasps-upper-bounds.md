+++
schema_version = 1
id = "pbqp-084"
key = "vac-branching"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-083"]
+++
# Evaluate VAC-based branching and RASPS upper bounds

## Outcome

VAC-based variable ordering and RASPS upper-bound probing are measured on top of `pbqp.dfs_bab_wdeg_vac`, and each one that improves a track lands as a benchmark-only configuration that proof mode accepts.

## Context

D16 in `brief.md` puts VAC-based branching and upper-bound heuristics last on the bound path, in S5b (brief.md:567–570). toulbar2 branches using VAC's information and probes for upper bounds with RASPS, a limited search on the zero-cost tuples that VAC leaves ([propagation-and-bounds.md](../background/propagation-and-bounds.md) §3). Ordering needs no proof step, and solutions are logged with `soli`, so both fit proof mode once VAC does (vac-proof). Read the [search slice](../slices/search.md).

## Boundaries

- Bounded: at most these two techniques, each behind one benchmark-only id; no registration.
- Code for a technique that improves neither track is not merged; the record says how to reproduce its measurement.
- Any part that would need a proof step beyond ordering and `soli` is refused in proof mode with the typed error.

## Done when

- [x] Each technique is measured against `pbqp.dfs_bab_wdeg_vac` on the gap and compiler manifests, and the result is recorded in toulbar2-gap.md with commit, machine and settings.
- [x] A technique that improves a track has a named configuration covered by the exact-search oracle checks, with proven optima agreeing with toulbar2 and VeriPB accepting its proofs on brute-forceable fixtures.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Evaluated VAC-integrality branching and RASPS dives against pbqp.dfs_bab_wdeg_vac; both tie on the gap and compiler tracks (RASPS -0.91% on the four-run gap mean), so neither lands. Results, findings and reproduction are in toulbar2-gap.md section 8; the code is kept as target/pbqp-084/vac-int-rasps.patch.

Validation:

- Implementer: just check exit 0 after reverting code, git diff --check, zdev check ok. Verifier-2 PASS (verifier-1 FAIL on reproduction notes and two figures, fixed by coordinator): 186 benchmark records, load logs, optima and PAR2 rechecked; patch applies to 628f5c9.
