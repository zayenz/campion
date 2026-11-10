+++
schema_version = 1
id = "pbqp-041"
key = "edac"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "bounds"
blocked_by = ["pbqp-040"]
+++
# Enforce EDAC with an iteration budget

## Outcome

The engine can enforce EDAC (FDAC plus existential arc consistency) with a per-run work budget that falls back to FDAC, run as benchmark configuration `pbqp.dfs_bab_edac`.

## Context

In plain DFS, toulbar2 with EDAC* proves CELAR6-SUB0 in 154 nodes, CELAR7-SUB0 in 424, example in 256 and cap131 in 139 ([toulbar2-gap.md](../background/toulbar2-gap.md) §2). EAC makes every node keep one option of zero unary cost that is fully supported on every incident edge, extending neighbour costs into edges when needed ([propagation-and-bounds.md](../background/propagation-and-bounds.md) §1 and §3). toulbar2 bounds the EAC work (`maxEACIter`, 10000 by default) and falls back to FDAC; D16 in `brief.md` adopts that policy. Build on the FDAC class, configuration field, property checks and f64 stopping rule from the fdac task. Note that `Engine::run` drops queued work when it stops early and DFS abandons a partial result (`search/dfs.rs`), so running out of EAC budget must not stop the engine.

## Boundaries

- Every move goes through the EPT kernel, so i64 root certificates keep checking (D9).
- Value ordering stays as it is; using the EAC support for value order is a separate measured change.

## Done when

- [x] The configuration field also selects EDAC, and `exact::Config::DFS_BAB_EDAC` (id `pbqp.dfs_bab_edac`) uses it with a documented budget. The documentation defines the counted unit of EAC work and states that the budget resets for each propagation run at a search node.
- [x] When the budget runs out, EAC stops for that run and the remaining FDAC work completes; the run does not end partial for that reason.
- [x] The property checks are extended: on an EDAC closure reached within budget, FDAC holds and every live node has one option of zero unary cost with full support on every incident live edge. A focused example shows EAC raising c₀ where FDAC alone does not.
- [x] Tests cover an exhausted and a sufficient budget, FDAC holding after fallback, and the budget resetting deterministically after undo and replay.
- [x] The exact-search oracle checks cover EDAC for i64 and dyadic f64, and certificates check.
- [x] Manifests run `pbqp.dfs_bab_edac` on the instances of `benchmarks/pbqp-dfs-bab.toml` and the gap manifest, proven optima agree with toulbar2, and the task result compares nodes and time of `pbqp.dfs_bab`, `pbqp.dfs_bab_fdac` and `pbqp.dfs_bab_edac` with toulbar2's bare EDAC* reference, with machine-readable results kept outside tracked code.

## Validation

- Run `just check`.
- Run `just bench` on the new and existing manifests from a clean checkout of the committed change, the toulbar2 cross-check with the new manifests, and the reference script at `LcLevel = 4`.

## Result

Added EDAC* as a sixth, lowest-priority propagation class, existential projection, selected by exact::Consistency::Edac { budget } and exposed as Config::DFS_BAB_EDAC (id pbqp.dfs_bab_edac, budget 10,000; other budgets have no id). One budget unit is one existential repair (a node with no existentially supported option gets full supports on every incident live edge); the budget resets per propagation run, and on exhaustion EAC drops its work while NC*, AC* and DAC still reach their fixpoint, ending in the FDAC* state, never partial. The full-support repair is shared with directional projection (full_supports.rs); FDAC behaviour and node counts are unchanged. Moves are EPTs; i64 certificates check. Gap track (60 s, PAR2): dfs_bab 5/8, 45.19 s; dfs_bab_fdac 7/8, 21.24 s; dfs_bab_edac 8/8, 7.22 s; toulbar2 bare EDAC* 7/8, 15.01 s. cap131 proved in 645 nodes (FDAC unproved), example 86,078 -> 23,596 nodes, CELAR7-SUB0 413 -> 219, CELAR6-SUB0 5,785 -> 5,847 (tb2 154), CELAR6-SUB1 228,198 nodes in about 56 s of the 60 s limit. Generated track: 19/19, 1,057 -> 1,041 nodes (tb2 451). Existing configurations unchanged. JSONL in target/pbqp-041/ (working tree; rerun on the commit by the coordinator).

Validation:

- just check passed
- dfs_bab 1,294, wdeg 240 and fdac 1,057 node totals unchanged
- just bench on the EDAC, FDAC and baseline manifests: no contradictions
- just crosscheck-toulbar2 on both EDAC manifests: 27 ok, 0 failures
- toulbar2 bare EDAC* reference reproduced 154, 424, 256 and 139 nodes
- Codex verifier full review passed
