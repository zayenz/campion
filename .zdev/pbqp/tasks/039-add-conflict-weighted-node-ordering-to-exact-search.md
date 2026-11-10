+++
schema_version = 1
id = "pbqp-039"
key = "wdeg"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "bounds"
blocked_by = ["pbqp-038"]
+++
# Add conflict-weighted node ordering to exact search

## Outcome

Exact search can order nodes by dom/wdeg with last-conflict, as a benchmark configuration `pbqp.dfs_bab_wdeg`, and its effect is measured against `pbqp.dfs_bab`.

## Context

The gap study ([toulbar2-gap.md](../background/toulbar2-gap.md)) found that search features matter when the bound is weak: under AC*, toulbar2's defaults prove CELAR6-SUB1 in 3.4 s, which neither campion nor toulbar2's plain EDAC search does in 60 s. The ablation did not separate dom/wdeg and last-conflict from HBFS there; dom/wdeg with last-conflict is the planned candidate (D17 in `brief.md`, BAB integration). It also found that LLVM's rule, the current ordering, ranks nodes by the spill option's cost, which means nothing off register allocation. dom/wdeg picks the node with the smallest ratio of live options to the summed weights of its live edges; each edge starts at weight 1 and gains 1 whenever a failure is blamed on it. Last-conflict branches again on the node of the last failed decision while that node stays unassigned (Lecoutre et al. 2009).

Failure information currently stops inside `SearchState`: `run_engine` in `crates/campion-pbqp/src/search.rs` discards the engine's `Wipeout { node }` (`propagation.rs`), search `Fail` events (`search/events.rs`) carry only the path and bounds, and `Reason::Bound` in `working/explanation.rs` names no edge. Add the smallest search-local feedback that ordering needs. The ordering rules in `crates/campion-pbqp/src/heuristic/selection.rs` are stateless and read only the graph; `search/dfs.rs` calls `order.select`; `exact::Config` in `exact.rs` selects the ordering. Follow pbqp-031's `pbqp.dfs_bab_rii` for a named `Config` with an id that `algorithms.toml` does not register, wired through `runner.rs`, `campion-bench` and manifests.

## Boundaries

- `pbqp.dfs_bab` and the RN heuristic configurations keep their behaviour and results.
- Weights are search statistics, not search state: they survive backtracking, never prune, and stay deterministic under D18.
- No conflict analysis or learning, and no registration or promotion.

## Done when

- [x] `exact::Config::DFS_BAB_WDEG` (id `pbqp.dfs_bab_wdeg`) searches with dom/wdeg and last-conflict. Its documentation states how hard-support wipeouts, bound failures and failures with no attributable edge are blamed, the tie-breaking rule, the handling of a node without live edges, and the weight lifetime of RII-created edges, so that a later edge reusing an index does not inherit a weight.
- [x] Focused tests show a failure changing a later dom/wdeg choice, weights surviving undo, and last-conflict choosing its node while eligible and being ignored once that node is assigned or eliminated.
- [x] The existing exact-search oracle checks cover the configuration, and repeated runs with no time limit, or a fixed node limit, give identical node counts.
- [x] Manifests run `pbqp.dfs_bab_wdeg` on the instances of `benchmarks/pbqp-dfs-bab.toml` and the gap manifest, and its proven optima agree with toulbar2 through the cross-check with explicit manifests.
- [x] Machine-readable results for `pbqp.dfs_bab` and `pbqp.dfs_bab_wdeg` (commit, machine, configuration, status, incumbent, lower bound, nodes, seconds) are kept outside tracked code, and the task result summarises solved count, PAR2 and the remaining gaps. Timeouts are measurements, not failures.

## Validation

- Run `just check`.
- Run `just bench` on the new and existing manifests from a clean checkout of the committed change, and the toulbar2 cross-check with the new manifests.

## Result

Added dom/wdeg with last-conflict as exact::Config::DFS_BAB_WDEG (id pbqp.dfs_bab_wdeg, benchmark-only). Propagation records the latest edge step as the blamed edge; Outcome::Failed carries it to DFS, which reports failed branches to a NodeOrder. WeightedDegree keeps edge weights keyed by index and EdgeGeneration outside the trail, so they survive undo and RII edges at reused indices start at 1. exact::Order {Rule(Selection), WeightedDegree} replaces Config::order: Selection. Results (M1 Max, 60 s, PAR2 unsolved=120 s): pbqp-dfs-bab 19/19 for both ids, PAR2 0.00047 s -> 0.00019 s, 1294 -> 240 nodes; gap 5/8 -> 6/8, PAR2 45.19 s -> 30.38 s; CELAR6-SUB0 5739 -> 2865 nodes, CELAR7-SUB0 10291 -> 2228, example proved in 2.35 s (165,647 nodes). Remaining gaps: CELAR6-SUB1 and cap131 unproved (cap131 best 8442869, optimum 7934385); CELAR SUB0 still about 10-15x slower than toulbar2. JSONL in target/pbqp-039/ (measured on the working tree over eabcf19; rerun on the commit by the coordinator).

Validation:

- just check passed
- pbqp.dfs_bab status, cost, lower bound and node counts identical to eabcf19 on pbqp-dfs-bab.toml and pbqp-public.toml
- just bench on pbqp-dfs-bab, pbqp-dfs-bab-wdeg, pbqp-public, pbqp-gap, pbqp-gap-wdeg exit 0 with no contradictions
- just crosscheck-toulbar2 on the two wdeg manifests: 25 ok, 0 MISMATCH, 2 UNPROVEN timeouts (CELAR6-SUB1, cap131)
- Codex verifier full review passed
