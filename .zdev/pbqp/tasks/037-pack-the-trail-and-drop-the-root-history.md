+++
schema_version = 1
id = "pbqp-037"
key = "compact-trail"
area = "pbqp"
status = "open"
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

- [ ] Trail entries are packed, and ids or positions that exceed the packed widths fail with a clear error rather than being narrowed silently.
- [ ] Undo restores every overwritten Δ, unary, projected and c₀ value exactly, including repeated writes between checkpoints. Alongside the existing i64 and dyadic properties, a focused non-dyadic f64 regression compares restored `to_bits()` values and includes a sequence where subtracting moved amounts would fail to restore the original bits.
- [ ] Root history is dropped only after its notifications are delivered and the proof, move and root baselines are captured through the observer and journal interfaces. The reset gives the state a new history token and resets caches and checkpoints; no checkpoint, journal cursor or other consumer keeps an offset into discarded history. A focused test captures the root baseline, drops history, rejects the old handles, and shows correct propagation, move listing and undo above the new root. No S6 proof logger is required.
- [ ] With the optional move journal enabled, the Δ and unary → c₀ moves since a checkpoint can be listed, shown by a test; with it disabled no journal is kept.
- [ ] Peak trail bytes and DFS-style apply/undo throughput on uniform n = 1000, d = 16 and the regalloc generator, before and after, are recorded in the task result, and throughput is not slower beyond run-to-run noise.

## Validation

- Run `just check`.
- Run `just msrv`.
