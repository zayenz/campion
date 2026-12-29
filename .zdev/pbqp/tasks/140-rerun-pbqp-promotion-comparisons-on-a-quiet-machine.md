+++
schema_version = 1
id = "pbqp-140"
key = "pbqp-load-free-promotion-rerun"
area = "pbqp"
status = "open"
complexity = "standard"
priority = "high"
blocked_by = []
+++
# Rerun the close PBQP promotion calls on a quiet machine

## Outcome

The promotion choices that rested on margins below load noise are rerun as paired comparisons with the same seeds and budgets on a quiet machine, and docs/algorithms/pbqp-*.md state the confirmed winner or record a follow-up promotion change.

## Context

Only close calls are rerun (decided 2026-12-12 after the external review); there is no need to rerun every historical ablation. The close calls, each won by a margin smaller than the ~7% noise measured on identical work under load (one-minute load averages 11–273 on 10 cores):

- `pbqp.fusion` against `pbqp.lns` (docs/algorithms/pbqp-fusion.md): LNS leads on every load-independent count (72 of 72 best-known against 71 of 72) and led on a quieter run at load ~10; fusion's lead came from compiler figures that load decides.
- `pbqp.dfs_bab_wdeg_edac_ls` against `pbqp.dfs_bab_wdeg_edac` (docs/algorithms/pbqp-dfs-bab-wdeg-edac-ls.md): the local-search seed ranked first by 1.6%.
- `pbqp.phbfs_wdeg_edac` against `pbqp.dhbfs_wdeg_edac` at 4 and 8 threads (docs/algorithms/pbqp-phbfs-wdeg-edac.md): parallel HBFS ranked first by 1.5% and 2.4%; the brief (D17, parallel configuration for S3) names this rerun.

Use the seeds, node budgets, time limits and manifests of the original runs (pbqp-067 and pbqp-077; pbqp-106 has since replaced their per-solver manifests by one per track, run with `--solver`; see [parallel-speedup.md](../background/parallel-speedup.md) and [primal-and-proofs.md](../background/primal-and-proofs.md)). Rank by the rule that made each original choice (brief D17) and report the load-independent counts (proved, best-known reached, nodes) beside the timings. Run paired contenders back to back under the brief's Evaluation rule, recording the one-minute load before and after each segment, and run when the load is below the core count, because these decisions depend on speed. A human makes the promotion call if a winner flips.

## Boundaries

- Record commit hash, hardware, OS, and load averages before and after every benchmark segment.
- Do not commit raw JSONL evidence; update only the summary tables in docs/algorithms/pbqp-*.md and, if a winner changes, record a follow-up promotion task for `algorithms.toml` and the bindings.

## Done when

- [ ] Paired runs with the original seeds and budgets complete for fusion against LNS on the pairwise and compiler tracks, the local-search seed against the default, and parallel against deterministic HBFS at 4 and 8 threads, with load readings below the core count or marked as measured under load.
- [ ] Each comparison's winner is confirmed or a follow-up promotion change is recorded.
- [ ] docs/algorithms/pbqp-fusion.md, pbqp-dfs-bab-wdeg-edac-ls.md and pbqp-phbfs-wdeg-edac.md give the new figures.

## Validation

- Run `just pbqp-study summarize <output-dir>` on the runs.
- Run `just check`.
