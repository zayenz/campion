+++
schema_version = 1
id = "pbqp-041"
key = "edac"
area = "pbqp"
status = "open"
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

- [ ] The configuration field also selects EDAC, and `exact::Config::DFS_BAB_EDAC` (id `pbqp.dfs_bab_edac`) uses it with a documented budget. The documentation defines the counted unit of EAC work and states that the budget resets for each propagation run at a search node.
- [ ] When the budget runs out, EAC stops for that run and the remaining FDAC work completes; the run does not end partial for that reason.
- [ ] The property checks are extended: on an EDAC closure reached within budget, FDAC holds and every live node has one option of zero unary cost with full support on every incident live edge. A focused example shows EAC raising c₀ where FDAC alone does not.
- [ ] Tests cover an exhausted and a sufficient budget, FDAC holding after fallback, and the budget resetting deterministically after undo and replay.
- [ ] The exact-search oracle checks cover EDAC for i64 and dyadic f64, and certificates check.
- [ ] Manifests run `pbqp.dfs_bab_edac` on the instances of `benchmarks/pbqp-dfs-bab.toml` and the gap manifest, proven optima agree with toulbar2, and the task result compares nodes and time of `pbqp.dfs_bab`, `pbqp.dfs_bab_fdac` and `pbqp.dfs_bab_edac` with toulbar2's bare EDAC* reference, with machine-readable results kept outside tracked code.

## Validation

- Run `just check`.
- Run `just bench` on the new and existing manifests from a clean checkout of the committed change, the toulbar2 cross-check with the new manifests, and the reference script at `LcLevel = 4`.
