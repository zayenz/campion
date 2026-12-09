+++
schema_version = 1
id = "pbqp-140"
key = "pbqp-load-free-promotion-rerun"
area = "pbqp"
status = "open"
complexity = "standard"
priority = "normal"
blocked_by = []
+++
# Rerun PBQP promotion comparisons on a quiet machine

## Outcome

Promoted PBQP preview configurations (phbfs_wdeg_edac vs dhbfs_wdeg_edac, dfs_bab_wdeg_edac_ls vs dfs_bab_wdeg_edac, and fusion vs lns) are backed by quiet-machine measurements with load below core count, and docs/algorithms/pbqp-*.md reflect the verified results.

## Context

docs/algorithms/pbqp-phbfs-wdeg-edac.md, pbqp-dfs-bab-wdeg-edac-ls.md, and pbqp-fusion.md all warn that their promoted configurations won on wall-time/PAR2/primal-integral margins smaller than the ~7% noise measured under heavy machine load (one-minute load averages 11–273 on 10 cores). On pbqp.fusion vs pbqp.lns, LNS leads on every load-independent metric (72/72 best-known vs 71/72) and led on a quieter run (load ~10). Running clean, quiet-machine head-to-head benchmarks requires an unloaded machine and a human promotion call if any winner flips.

## Boundaries

- Record commit hash, hardware, OS, and load averages before and after every benchmark segment.
- Do not commit raw JSONL evidence; update only the summary tables in docs/algorithms/pbqp-*.md and (if a winner changes) algorithms.toml and bindings in a follow-up.

## Done when

- [ ] Quiet-machine paired runs complete for (1) phbfs_wdeg_edac vs dhbfs_wdeg_edac at 4 and 8 threads, (2) dfs_bab_wdeg_edac_ls vs dfs_bab_wdeg_edac, and (3) fusion vs lns on both pairwise and compiler tracks.
- [ ] Each comparison's winning configuration is confirmed or a follow-up promotion change is recorded.
- [ ] docs/algorithms/pbqp-phbfs-wdeg-edac.md, pbqp-dfs-bab-wdeg-edac-ls.md, and pbqp-fusion.md are updated with the quiet-machine numbers.

## Validation

- just pbqp-study summarize <output-dir> ...
- just check
