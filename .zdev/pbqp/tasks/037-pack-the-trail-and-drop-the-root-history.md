+++
schema_version = 1
id = "pbqp-037"
key = "compact-trail"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-035", "pbqp-036"]
+++
# Pack the trail and drop the root history

## Outcome

The trail stores packed entries that still restore i64 and f64 states exactly, root history is dropped at the search root, and D19's listable moves come from a separate optional move journal.

## Context

D17 (settled 2026-11-09) adopts a compact, exact trail; read §5.3 of [state restoration](../background/state-restoration.md), which holds the contract, and D19 in `.zdev/pbqp/brief.md`. Each `Change<C>` entry in `crates/campion-pbqp/src/working.rs` is 48 bytes, sized by `EdgeMoved`; under NC and AC* about half is padding. Root propagation leaves up to 63,869 entries (3.1 MB) at n = 1000 that search never undoes. This task follows the search state, the complete fork and the reason interfaces so the encoding builds on concrete checkpoint, fork, history-token and evidence-lifetime semantics. The existing exact-undo property uses only dyadic `draw / 8.0` costs, which avoids rounding. Saving only a moved amount is wrong for f64, so every overwritten Δ, unary, projected and c₀ value is kept, including repeated writes.

## Boundaries

- Do not change the public semantics of `SearchState`, fork or reasons.
- Adopt saving a value once per level only if the measurement in this task shows it earns its complexity; record the result either way.

## Done when

- [x] Trail entries are packed, and ids or positions that exceed the packed widths fail with a clear error rather than being narrowed silently.
- [x] Undo restores every overwritten Δ, unary, projected and c₀ value exactly, including repeated writes between checkpoints. Alongside the existing i64 and dyadic properties, a focused non-dyadic f64 regression compares restored `to_bits()` values and includes a sequence where subtracting moved amounts would fail to restore the original bits.
- [x] Root history is dropped only after its notifications are delivered and the proof, move and root baselines are captured through the observer and journal interfaces. The reset gives the state a new history token and resets caches and checkpoints; no checkpoint, journal cursor or other consumer keeps an offset into discarded history. A focused test captures the root baseline, drops history, rejects the old handles, and shows correct propagation, move listing and undo above the new root. No S6 proof logger is required.
- [x] With the optional move journal enabled, the Δ and unary → c₀ moves since a checkpoint can be listed, shown by a test; with it disabled no journal is kept.
- [x] Peak trail bytes and DFS-style apply/undo throughput on uniform n = 1000, d = 16 and the regalloc generator, before and after, are recorded in the task result, and throughput is not slower beyond run-to-run noise.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Packed trail in new working/trail.rs: one u64 header per change (kind bits 0-2, node/edge id bits 3-34, option/bucket bits 35-62, side bit 63) plus side stacks for overwritten values (two per cost move or projection) and disconnection positions; 8/16/24 B per entry instead of 48 B. Width overflows panic with a clear message at construction, in create_edge and at pack sites (cold helper), never narrowed. Undo pops the saved old values LIFO, so every Δ, unary, projected and c₀ value restores bit for bit, including repeated writes. WorkingGraph::drop_history (asserts delivery, new epoch and history token, HistoryDropped event, returns the journal) and SearchState::drop_root_history (Stable and at its root only; carries engine trust; clears checkpoints; re-roots like a fork; new local history); DFS drops right after the root certificate. Optional move journal (Settings.move_journal, off by default) lists Δ and unary→c₀ moves since a checkpoint via SearchState::moves_since. Measurements (Apple M1 Max, 5+5 alternating processes, 15 sample medians; DFS node counts and incumbents identical): peak trail below the root uniform n=1000 d=16 5.51 MB → 1.03 MB logical (6.29 → 1.64 MB allocated), regalloc 13.99 → 6.21 MB (25.2 → 8.65 MB allocated), root histories of 3.07 and 0.83 MB dropped before search; throughput medians DFS ns/node +0.5 %/+0.3 %, apply/propagate/undo cycle +0.9 %/+0.7 %, dive +0.7 %/+1.4 %, undo per entry −2 to −5 %, all within the 2 % noise rule (a first run was 12-19 % slower on undo until push/pop were inlined). Save-once rejected: it would cut the packed peak by only about 3.5 % (35,840 B uniform, 218,536 B regalloc) while its stamps need 374,712 B and 3,403,996 B.

Validation:

- just check (just rust; just python cpp: 503 Python tests, ctest 6/6); just msrv (1.88)
- tests/heuristic_results.rs byte-identical; exact solver results unchanged
- zdev check pbqp; git diff --check
- planner claude-opus-5-5 high; verifier gpt-6.1-sol pass with no findings
