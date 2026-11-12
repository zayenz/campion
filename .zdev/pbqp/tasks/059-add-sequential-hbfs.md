+++
schema_version = 1
id = "pbqp-059"
key = "hbfs"
area = "pbqp"
status = "done"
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

- [x] `exact::Config` can select HBFS, and `pbqp.hbfs_wdeg_edac` uses it with dom/wdeg, last-conflict and EDAC; the documentation states the node order, the Z adaptation and how the global bound is computed.
- [x] The exact-search oracle checks cover the configuration for i64 and dyadic f64, certificates check, and repeated runs with a fixed node limit give identical results and node counts.
- [x] Focused tests show that reported lower bounds never decrease and never exceed the optimum, and that an open node is pruned once its bound reaches the incumbent.
- [x] Manifests run `pbqp.hbfs_wdeg_edac` on the gap, mid-sized and compiler manifests, its proven optima agree with toulbar2 through the cross-check, and the task result compares solved count, PAR2 and final lower bounds with `pbqp.dfs_bab_wdeg_edac`.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout of the committed change, on the M1 Max with one run at a time.

## Result

Sequential HBFS as pbqp.hbfs_wdeg_edac: exact::Strategy::Hbfs runs the DFS core as a dive engine with backtrack limit Z, over a PBQP-free path-prefix store and open list (search/frontier.rs). Node order: least bound, ties to greatest depth, then the most recently suspended. Open nodes are restored by batched replay from the root, with bound max(stored, replayed c0). Z starts at 1, adapts to keep recomputation within 5-10 %, and is capped at 2^14. The global lower bound is the min of the incumbent, the least open bound, the dive stack and abandoned regions. Proof mode refuses HBFS with ProofError::Unsupported(Unsupported::Hbfs) before writing. Existing configurations keep their node counts (1294/240/1041). Against pbqp.dfs_bab_wdeg_edac at 60 s (PAR2 counts an unsolved run as 120 s): gap 7/8 solved, PAR2 15.05 (DFS 8/8, 5.15); mid 16/16, 0.83 (DFS 16/16, 0.57); compiler 25/30, 20.11 (DFS 25/30, 20.44). On the pairwise track HBFS loses CELAR6-SUB1, ending with lower bound 573 against an optimum of 2669; it proves it in 137.5 s at 300 s, against DFS's 98.3 s, with 36 % more nodes. On the instances both leave unproved, final bounds are equal. The compiler replay risk did not materialise: replay took 0.8 % and undo 2.9 % of a profile. HBFS explores 3.8-4.5x fewer nodes on the sqlite instances because best-first order picks shallow, expensive nodes. Recorded in state-restoration.md section 8 and brief question 6.

Validation:

- cargo fmt check and just check passed (Rust, 515 Python and 6 C++ tests). just bench on pbqp-gap-hbfs, pbqp-mid-hbfs and pbqp-compiler-hbfs, plus campion-bench on derived dfs_bab_wdeg_edac copies, ran one at a time on the M1 Max under heavy load from other sessions (load 40-350), so times are noisy and node counts and bounds are reliable. They ran on the working tree identical in code to the commit. just crosscheck-toulbar2 on the three HBFS manifests gave 48 ok, 6 UNPROVEN and 0 MISMATCH. git diff --check passed. The independent Codex verifier passed after one documentation fix on the global bound.
