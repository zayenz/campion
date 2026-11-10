+++
schema_version = 1
id = "pbqp-040"
key = "fdac"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "bounds"
blocked_by = ["pbqp-038"]
+++
# Enforce FDAC during exact search

## Outcome

The propagation engine can enforce FDAC (AC* plus directional arc consistency along a fixed node order), selected per configuration and run as benchmark configuration `pbqp.dfs_bab_fdac`, with certificates that still check.

## Context

The gap study ([toulbar2-gap.md](../background/toulbar2-gap.md)) shows the gap to toulbar2 is mostly the bound: in plain DFS, toulbar2 needs 1,106,628 nodes on CELAR6-SUB0 with AC*, 3,415 with FDAC* and 154 with EDAC*. FDAC is the first step on the D16 path. DAC extends a node's unary costs into its edges towards earlier nodes in a fixed order and projects them there, so cost collects and reaches c₀. FDAC holds AC* and DAC together; [propagation-and-bounds.md](../background/propagation-and-bounds.md) §1 states each property exactly and §3 (item 5) places DAC in the engine.

The engine in `crates/campion-pbqp/src/propagation.rs` runs fixed-priority classes, with AC* split between `propagation/unary_projection.rs` and `propagation/edge_projection.rs`; DAC is a new class after them. `check_projected` in `propagation.rs` already checks NC and AC* properties in tests. The kernel has `extend_edge` and `project_edge` in `working.rs`. `Engine::run` drops queued work when it stops early, and DFS treats a partial result as an abandoned region (`explore_next_branch` in `search/dfs.rs`), so FDAC must reach its fixpoint, or a deliberately defined weaker state, without becoming partial. Read D16 and D17 in `brief.md` for engine coupling: the forward change feed, residues as hints trusted only under the history token, and created-edge identity. The configuration seam is `exact::Config` in `exact.rs`; follow pbqp-031 for an unregistered benchmark id.

## Boundaries

- Every move goes through the EPT kernel, so i64 root certificates keep checking with `Certificate::check` (D9).
- Propagation order stays deterministic (D18); `pbqp.dfs_bab` keeps AC* and its results.

## Done when

- [x] A configuration field selects AC* or FDAC, and `exact::Config::DFS_BAB_FDAC` (id `pbqp.dfs_bab_fdac`) uses FDAC. The documentation states the fixed DAC order, how created edges take part in it, and the deterministic f64 stopping rule, including whether its result is a closure or a weaker state.
- [x] The propagation-property checks are extended: on an uncapped i64 FDAC closure, NC and AC* hold, and every live option at the earlier endpoint of each edge has a support at the later endpoint whose effective edge cost and unary cost are both zero. A focused example shows DAC raising c₀ where AC* alone does not.
- [x] A test with non-dyadic f64 costs that round exercises the f64 stopping rule and terminates.
- [x] The existing exact-search oracle checks cover FDAC for i64 and dyadic f64, i64 root certificates check, and replaying a path twice under the same bound gives identical states.
- [x] Manifests run `pbqp.dfs_bab_fdac` on the instances of `benchmarks/pbqp-dfs-bab.toml` and the gap manifest, proven optima agree with toulbar2, and the task result compares its nodes and time with `pbqp.dfs_bab` and with toulbar2's bare FDAC* reference from the gap-harness script, with machine-readable results kept outside tracked code.

## Validation

- Run `just check`.
- Run `just bench` on the new and existing manifests from a clean checkout of the committed change, the toulbar2 cross-check with the new manifests, and the reference script at `LcLevel = 3`.

## Result

Added FDAC* as a fifth propagation class, directional projection, selected by exact::Config::consistency (Consistency::{AcStar, Fdac}) and exposed as Config::DFS_BAB_FDAC (id pbqp.dfs_bab_fdac, benchmark-only). DAC order is ascending node id (toulbar2's default); the queue pops the latest node first (brief D16 clarified); a wave rule bounds every run, so i64 reaches the FDAC* closure and f64 a documented weaker deterministic fixpoint. Moves are EPTs through the existing kernel; i64 certificates check. Gap track (60 s, PAR2 unsolved=120 s): dfs_bab 5/8, 45.2 s; dfs_bab_fdac 7/8, about 21.3 s; toulbar2 bare FDAC* 7/8, 15.3 s. CELAR6-SUB0 5,739 -> 5,785 nodes (tb2 3,415), CELAR7-SUB0 10,291 -> 413 (tb2 894), example proved in 86,078 nodes / 2.2 s, CELAR6-SUB1 proved in 246,194 nodes / 47.5 s, cap131 unproved with lower bound 7,455,800 (AC* 6,240,697; optimum 7,934,385; tb2 bare FDAC* 2.5 s). Generated track: 19/19, 1,294 -> 1,057 nodes (tb2 497). Existing configurations unchanged. JSONL in target/pbqp-040/ (working tree; rerun on the commit by the coordinator).

Validation:

- just check passed
- pbqp.dfs_bab (1,294) and pbqp.dfs_bab_wdeg (240) node totals unchanged
- just bench on the FDAC and baseline manifests: no contradictions
- just crosscheck-toulbar2 on both FDAC manifests: 26 ok, 0 MISMATCH, cap131 UNPROVEN timeout
- toulbar2 bare FDAC* reference reproduced 3,415 and 894 nodes on the CELAR SUB0s
- Codex verifier full review passed
