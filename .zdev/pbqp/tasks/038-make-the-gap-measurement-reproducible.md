+++
schema_version = 1
id = "pbqp-038"
key = "gap-harness"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "bounds"
blocked_by = []
+++
# Make the gap measurement reproducible

## Outcome

A fresh checkout can rerun the gap study: a manifest fetches all eight public gap instances, the toulbar2 cross-check accepts explicit manifests, and a committed script measures toulbar2's matching reference configurations with node counts.

## Context

The gap study ([toulbar2-gap.md](../background/toulbar2-gap.md)) used throwaway scripts and a local cache. Every S5a task must compare against it, so this task makes it reproducible first. Today `just crosscheck-toulbar2` (`justfile`) takes no arguments and always checks `benchmarks/pbqp-dfs-bab.toml` and `benchmarks/pbqp-public.toml`; `toulbar2()` in `benchmarks/toulbar2_crosscheck.py` runs toulbar2 at its defaults and returns no node count. CELAR6-SUB1, cap131 and example are deliberately excluded from `benchmarks/pbqp-public.toml` (see its header) because `pbqp.dfs_bab` does not prove them. The matching reference settings are listed under Evaluation in `brief.md` and in `toulbar2-gap.md` §1: plain DFS with `hbfs = 0`, `weightedDegree = 0`, `lastConflict = False`, `DEE = 0`, `elimDegree = -1`, `elimDegree_preprocessing = -1`, `dichotomicBranching = 0`, and `LcLevel` 1, 3 or 4 (set by integer assignment; it has no Python getter). Each toulbar2 run needs a fresh process because toulbar2 keeps global state.

## Boundaries

- No solver or campion-bench changes beyond accepting what the manifest and scripts need.
- `just crosscheck-toulbar2` with no arguments keeps checking the two current manifests.

## Done when

- [x] A gap manifest lists CELAR6-SUB0, CELAR7-SUB0, warehouse, smallLibfirmGraph, problematic, CELAR6-SUB1, cap131 and example with pinned URLs and checksums, and a fresh checkout fetches all of them.
- [x] The gap manifest gives `known` optima for all eight instances, and runs of `pbqp.dfs_bab` that stop at the limit on CELAR6-SUB1, cap131 and example pass `just bench` without a contradiction, as `crates/campion-bench/src/known.rs` already allows.
- [x] `just crosscheck-toulbar2` accepts explicit manifests.
- [x] A committed script runs toulbar2 at its defaults and in the bare configuration at a given `LcLevel`, one fresh process per run, and writes machine-readable records with instance, settings, status, cost, lower bound, nodes and seconds.
- [x] Rerunning it reproduces the toulbar2 node counts in `toulbar2-gap.md` §2 for the bare AC* and EDAC* configurations, or the task result explains any difference.

## Validation

- Run `just check`.
- Run the new script and `just crosscheck-toulbar2` with and without explicit manifests from a clean checkout.

## Result

Added benchmarks/pbqp-gap.toml with the eight gap instances (pinned URLs, sha256, known optima), let just crosscheck-toulbar2 take manifests (default unchanged), and added benchmarks/toulbar2_reference.py (just toulbar2-reference) running toulbar2 defaults and bare DFS at LcLevel 1/3/4 in fresh processes with node counts. Proof status uses toulbar2's limited flag because with hbfs=0 toulbar2 does not raise its lower bound at finish. The rerun reproduced every toulbar2 node count in toulbar2-gap.md section 2 exactly.

Validation:

- just check passed
- just crosscheck-toulbar2 passed with no arguments and with explicit current manifests; on the gap manifest it reports 3 UNPROVEN as designed
- just bench benchmarks/pbqp-gap.toml passed with no contradiction, including an empty-cache fetch of all eight files
- just toulbar2-reference reproduced bare AC*/FDAC*/EDAC* and default node counts; Codex verifier full review then focused recheck passed
