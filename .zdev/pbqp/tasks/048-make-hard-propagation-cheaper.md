+++
schema_version = 1
id = "pbqp-048"
key = "cheap-hard"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "perf"
blocked_by = []
+++
# Make hard propagation cheaper

## Outcome

Hard propagation revises an edge endpoint in less time, mostly by skipping work that cannot remove anything, with identical search results and a measured drop in time per node on the compiler and regalloc instances.

## Context

In the pbqp-045 profile ([toulbar2-gap.md](../background/toulbar2-gap.md) §5), hard propagation takes 23.3% of self time on ecjpake_zkp_write and 14.3% on the regalloc-30 instances. Its `revise` takes 12% on the compiler instance, mostly in domain and bitset subset tests, and `EdgeTables::view` takes 2.9% on CELAR6-SUB1. Domains are already one bitset per node (D4), so the cost is in how `revise` in `crates/campion-pbqp/src/propagation/hard.rs` uses them: it visits every option index `0..len`, live or not, and runs a full `is_subset` of the partner's domain against that row's ∞ mask for each one. Two shortcuts are sound. First, `has_infinity` false in the interned metadata (`crates/campion-pbqp/src/metadata.rs`) means the revision can never remove anything. Second, an option whose row has k ∞ entries keeps a finite partner whenever the partner has more than k live options, so an edge whose largest row ∞ count is below the partner's live count needs no scan. That needs complete counts over every row and every position. Do not use `worst_row` or `worst_col`: they serve LLVM's selection rules (`working.rs`) and leave out line 0 and position 0 (`worst_spill_free_count`, metadata.rs:79–83), so for [[∞, ∞], [∞, 0]] `worst_row` is 0 although row 0 has no finite entry. Count from the full `row_infinities` and `col_infinities` masks, and if the edge-level maximum is worth caching, add it as separate fields computed at interning. Other candidates are iterating live options only and per-option residual hard supports. Hard propagation has a unique fixpoint (D16), but the order of removals feeds the other classes, so keep the order. Read the [perf slice](../slices/perf.md).

## Boundaries

- Removals happen in the same order with the same reasons, and the blamed edge set in `step` is unchanged, so dom/wdeg and node counts are unaffected.
- The LLVM selection metadata (`worst_row`, `worst_col`, `unsafe_rows`, `unsafe_cols`) keeps its meaning and values.
- Matrix metadata stays computed at interning; no new per-search allocation on the revise path.

## Done when

- [x] `revise` avoids work that cannot remove an option, and its documentation states each shortcut, the metadata it reads and why it is sound.
- [x] Focused tests show the shortcuts remove exactly the options the plain revision removes, including for matrices with no ∞, an ∞ diagonal, rows with more ∞ entries than the partner has live options, and ∞ entries in option 0: [[∞, ∞], [∞, 0]] and its transpose, revised from both endpoints, with partner domains {0, 1}, {0} and {1}.
- [x] `pbqp.dfs_bab` and `pbqp.dfs_bab_wdeg_edac` give the same status, cost, lower bound and node count as the parent commit on every instance of `benchmarks/pbqp-mid.toml`, the gap manifest and `benchmarks/pbqp-compiler.toml` that finishes within the limit, and with the same fixed node limit on one unproved compiler instance.
- [x] The task result reports microseconds per node for `pbqp.dfs_bab_wdeg_edac` before and after on ecjpake_zkp_write, the regalloc-30 instances and CELAR6-SUB1, and the hard-propagation share in a new profile.

## Validation

- Run `just check`.
- Run `just bench` on the three manifests from a clean checkout of the committed change, on the M1 Max with one run at a time, and state the commit; keep the JSON lines under `target/`.

## Result

Hard revise skips work that cannot remove an option: a count bound from new most_row/col_infinities metadata (computed at interning from the full masks; worst_row/col untouched), else intersecting the endpoint's domain with each live partner option's ∞ set in a pre-sized scratch bitset that never allocates, also across forks. Removals, order, reasons and blame are unchanged. wdeg_edac µs/node on the M1 Max: ecjpake 17.6->13.3, regalloc-30 63.8->56.7 and 51.5->47.6, CELAR6-SUB1 272->237, compiler track 55.4->42.6; hard-propagation profile share CELAR6-SUB1 14.5->2.2%, ecjpake 31.3->8.9%, regalloc-30 15.4->7.1%, short 7.4->3.3%.

Validation:

- just check; git diff --check; focused revise-equivalence tests incl. [[∞,∞],[∞,0]] from both endpoints with partner domains {0,1},{0},{1}; 0 mismatches over 126 proved pairs (dfs_bab, wdeg_edac on gap, dfs-bab, mid, compiler) and node-limited ecjpake pairs against ffb9ef5; Codex verifier REWORK (scratch allocation) fixed by coordinator, focused recheck PASS on snapshot W3cbe910bf447fdc8
