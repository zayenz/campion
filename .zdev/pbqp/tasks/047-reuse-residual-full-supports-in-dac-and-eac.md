+++
schema_version = 1
id = "pbqp-047"
key = "full-support-residues"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "perf"
blocked_by = []
+++
# Reuse residual full supports in DAC and EAC

## Outcome

DAC and EAC find full supports by checking a stored residue before scanning the partner's domain, with search results unchanged and a measured drop in time per node.

## Context

The pbqp-045 profile ([toulbar2-gap.md](../background/toulbar2-gap.md) §5, Per-node cost) puts DAC and EAC full-support work at 22.7–52.8% of self time for the default `pbqp.dfs_bab_wdeg_edac`. It is the only phase above 15% on every instance class. `full_support_cost` in `crates/campion-pbqp/src/propagation/full_supports.rs` recomputes P(a), the least C̃(a, b) + c̃(b) over the partner's live options, for every `has_full_support` check and inside `full_support_costs`, and caches nothing. Its callers are `directional_projection.rs` and `existential_projection.rs`. toulbar2 keeps residual full supports. Campion already keeps residues for AC* in `edge_projection.rs`, with per-endpoint `residues`, an era that makes stale endpoints recheck, and an identity-based reset for created edges; follow that model. D16 in `brief.md` settles that residues are untrailed hints that are checked before use. A live residue b with C̃(a, b) + c̃(b) ≤ 0 proves P(a) ≤ 0. When the check fails, the full scan still decides, so every P(a) the repair uses, and therefore every move, stays the same. Read the [perf slice](../slices/perf.md).

## Boundaries

- Search behaviour does not change: moves, prunes and the blamed edge that dom/wdeg reads are the same as before.
- Residues are not trailed and are never trusted without a check; an edge created at a reused index starts with no residues.
- AC* edge projection and hard propagation are out of scope.

## Done when

- [x] DAC and EAC full-support checks try a residue before scanning, and the module documentation states when a residue is set, checked and dropped.
- [x] A property test on generated instances shows that full-support results computed with residues equal those of a full scan after random sequences of moves, removals, undo and created edges.
- [x] `pbqp.dfs_bab_fdac`, `pbqp.dfs_bab_edac` and `pbqp.dfs_bab_wdeg_edac` give the same status, cost, lower bound and node count as the parent commit on every instance of `benchmarks/pbqp-mid.toml`, the gap manifest and `benchmarks/pbqp-compiler.toml` that finishes within the limit, and with the same fixed node limit on CELAR6-SUB1 and one unproved compiler instance.
- [x] The task result reports microseconds per node for `pbqp.dfs_bab_wdeg_edac` before and after on CELAR6-SUB1 (60 s), cap131, CELAR6-SUB0 and the compiler track, and the full-support share in a new profile taken the way toulbar2-gap.md §5 took it.

## Validation

- Run `just check`.
- Run `just bench` on the three manifests for the three configurations from a clean checkout of the committed change, on the M1 Max with one run at a time, and state the commit; keep the JSON lines under `target/`.

## Result

DAC and EAC each own a FullSupports store of residual full supports, keyed by endpoint and reset on a new edge generation, untrailed and checked before every use; the scan exits at the first supporting option and otherwise folds exactly like lowest, so search results are unchanged. campion-bench manifests gain an optional node_limit key. wdeg_edac µs/node on the M1 Max: CELAR6-SUB1 412->271 (now proved in 46 s), cap131 484->297, CELAR6-SUB0 424->316, compiler track 73->56; DAC/EAC full-support profile share 52.8->27.7% (CELAR6-SUB1), 35.7->11.9% (ecjpake), 30.0->21.3% (regalloc-30), 22.7->8.2% (short).

Validation:

- just check; git diff --check; focused edge-reuse test and residue-vs-scan property test (both fail under mutation); 0 mismatches over 198 proved pairs (fdac, edac, wdeg_edac on gap, dfs-bab, mid, compiler) and 6 node-limited pairs against 02c5bf8; independent Codex verifier PASS on snapshot W1502b29395bc4246
