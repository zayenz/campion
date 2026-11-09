+++
schema_version = 1
id = "pbqp-033"
key = "flat-storage"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "exact"
blocked_by = []
+++
# Store Δ and unary costs in flat arrays

## Outcome

The working graph stores Δ in one contiguous array with per-edge offsets and unary costs in one contiguous array with per-node offsets, with unchanged behaviour and no slower propagation.

## Context

D17 (settled 2026-11-09) adopts flat numeric storage so a complete fork is cheap; read §5.2 of [state restoration](../background/state-restoration.md). Today Δ and unary costs are nested vectors in `crates/campion-pbqp/src/working.rs` (around lines 287 and 292). On uniform n = 1000, d = 16 a copy with the nested layout cost about 87 µs against 25 µs flat. The throwaway prototype commit `bdedb94` on branch `t3/28f6ca25` made this change and passed the library tests; use it as a reference, not as a patch to merge.

## Boundaries

- Keep the public API of `campion-pbqp` unchanged.
- Pack domains or adjacency only if a measurement in this task shows a benefit, and record that measurement.

## Done when

- [x] Δ and unary costs each live in one contiguous array with offsets, and no per-edge or per-node numeric vectors remain.
- [x] Heuristic results stay byte-identical (`tests/heuristic_results.rs`), and the certificate, reconstruction and exact undo tests pass for i64 and f64 costs.
- [x] Release-build timings of root propagation with NC and AC* and of a full graph copy on uniform n = 1000, d = 16 and the regalloc generator, before and after, are recorded in the task result, and propagation is not slower beyond run-to-run noise.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Δ and unary costs now each live in one contiguous array (DeltaSpan offsets per edge, unary_starts per node); created edges append a span and undo truncates it. Public API unchanged; domains and adjacency not packed. Release timings (uniform n=1000 d=16 seed 7; regalloc n=500 r=16 seed 7; 15 alternated sample medians): full copy −54 to −79 %; root propagation uniform NC +0.5 %, uniform AC* −2.0 %, regalloc NC −0.1 %, regalloc AC* +1.0 % (within the baseline's 87.1–88.3 ms session drift).

Validation:

- just check (Rust; Python and C++ via just python cpp after a uv sandbox block in the verifier), just msrv, git diff --check; heuristic results byte-identical; verifier gpt-6.1-sol pass with no findings.
