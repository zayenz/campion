+++
schema_version = 1
id = "pbqp-059"
key = "hbfs"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-058", "pbqp-053"]
+++
# Add sequential HBFS

## Outcome

Exact search can run hybrid best-first search on a new path-prefix store and open-node record, as benchmark configuration `pbqp.hbfs_wdeg_edac`, with an anytime global lower bound from its open list.

## Context

D12 makes sequential HBFS the first S3 step and D17 says the path-prefix store and open-node record are built with it as their first consumer, free of PBQP types so they can move later (D17, Location; [search-and-state.md](../background/search-and-state.md) §6). HBFS picks the open node with least bound, ties to greatest depth, restores it, runs DFS with at most Z backtracks and pushes the open right branches back; min lb over the open list is the global lower bound, and Z adapts to keep recomputation within [5%, 10%] with Z ≤ 2¹⁴ (search-and-state.md §1, from Allouche et al. 2015 and Beldjilali et al. 2022). An open node's bound is valid only under its path, assumptions and cutoff, and the larger of a replayed c₀ and the stored bound stays valid ([state-restoration.md](../background/state-restoration.md) §5.5). Use the restoration that restore-rerun recorded. HBFS is the S3 home of restarts for ordering robustness: dom/wdeg weights persist across jumps, as they survive undo today (`search/ordering.rs`). DFS is in `search/dfs.rs` and the configuration in `exact.rs`. Follow pbqp-039 for a benchmark-only named configuration wired through `runner.rs`, campion-bench and manifests. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Proof mode refuses HBFS with the typed error until the hbfs-proof task (D9).
- Existing configurations keep their behaviour and node counts; no registration or promotion.

## Done when

- [ ] `exact::Config` can select HBFS, and `pbqp.hbfs_wdeg_edac` uses it with dom/wdeg, last-conflict and EDAC; the documentation states the node order, the Z adaptation and how the global bound is computed.
- [ ] The exact-search oracle checks cover the configuration for i64 and dyadic f64, certificates check, and repeated runs with a fixed node limit give identical results and node counts.
- [ ] Focused tests show that reported lower bounds never decrease and never exceed the optimum, and that an open node is pruned once its bound reaches the incumbent.
- [ ] Manifests run `pbqp.hbfs_wdeg_edac` on the gap, mid-sized and compiler manifests, its proven optima agree with toulbar2 through the cross-check, and the task result compares solved count, PAR2 and final lower bounds with `pbqp.dfs_bab_wdeg_edac`.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout of the committed change, on the M1 Max with one run at a time.
