+++
schema_version = 1
id = "pbqp-049"
key = "perf-record"
area = "pbqp"
status = "open"
complexity = "routine"
afk = true
priority = "high"
slice = "perf"
blocked_by = ["pbqp-047", "pbqp-048"]
+++
# Record the per-node gain of the speed-ups

## Outcome

The default configuration's measured results and per-node profile are rerun on one commit containing both speed-ups and recorded in the gap study and the algorithm's documentation page.

## Context

Both speed-ups keep node counts, so only times change, but `docs/algorithms/pbqp-dfs-bab-wdeg-edac.md` and [toulbar2-gap.md](../background/toulbar2-gap.md) §5 (Per-node cost) state the times of pbqp-045. Rerun the default `pbqp.dfs_bab_wdeg_edac` with `just pbqp-study` on both tracks, as §5's Reproducing block does, and repeat the profile. The documentation rule in `docs/architecture.md` (Benchmarking) says a page states its measured figures and their commit.

## Boundaries

- No solver changes. Other configurations' records stay as measured.

## Done when

- [ ] toulbar2-gap.md gains a subsection with the rerun's PAR2 per track, microseconds per node against toulbar2's bare EDAC* on the §5 instances, and the new top phases of the profile, with commit, machine and settings.
- [ ] The documentation page's measured results and gap section match the rerun, with its commit.
- [ ] The task result names the largest remaining per-node phase as a candidate follow-up.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
- Run the study from a clean checkout, on the M1 Max with one run at a time.
