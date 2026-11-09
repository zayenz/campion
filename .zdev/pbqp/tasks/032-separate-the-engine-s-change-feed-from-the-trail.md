+++
schema_version = 1
id = "pbqp-032"
key = "change-feed"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = []
+++
# Separate the engine's change feed from the trail

## Outcome

The propagation engine learns what changed from a forward change feed that undo does not write, and trusts its cached data only under an explicit history token.

## Context

D17 (settled 2026-11-09) separates the engine's notifications from undo. Read D16 and D17 in `.zdev/pbqp/brief.md` and §3.2 and §5.1 of [state restoration](../background/state-restoration.md), which holds the contract.

Today the engine reads the trail to learn what changed: `WorkingGraph::changes_since` in `crates/campion-pbqp/src/working.rs` is consumed in `propagation.rs` (around lines 196–239). The fixpoint mark doubles as evidence that AC* residues are still trusted (`propagation.rs`, around line 212), AC*'s `set_up` counts `EdgeCreated` entries since a mark to tell which endpoint records are valid (`propagation/edge_projection.rs`, around lines 95–150), and `Mark` is a bare trail length. pbqp-024 fixed a queue-order bug that came from this coupling. The forward feed carries today's `GraphChange` payloads in FIFO order to every interested class, including changes made by decisions applied before a run; undo discards pending changes from the abandoned suffix. Created-edge endpoint records are reset by identity (for example a generation per created edge), installed before any notification can touch that endpoint. Residues stay validated hints.

## Boundaries

- Do not change the trail encoding or the Δ and unary storage layout; those are separate tasks.
- Do not build `SearchState`, checkpoints or fork; pbqp-025 builds them on this feed.
- Keep listing the Δ changes since a mark available for D19 consumers until the compact-trail task replaces it with a move journal.
- No advisor hierarchy or generic notification framework.

## Done when

- [x] The engine receives graph changes from a forward buffer in FIFO order, undo writes nothing to it, and the engine no longer reads the trail to learn what changed.
- [x] After an undo that leaves changes pending, the next propagation reaches the same result as an engine that reached the same fixpoint and never saw the abandoned changes; for hard propagation, whose closure does not depend on order, it also matches a fresh engine on the restored state.
- [x] Residues and created-edge endpoint records are trusted only under the engine's current history token; an undo past the engine's fixpoint followed by a different suffix of the same trail length does not count as continuity.
- [x] After undo, a created edge id reused by an unrelated edge of the same size gets fresh endpoint records, shown by a test.
- [x] Heuristic results stay byte-identical (`tests/heuristic_results.rs`), and the existing engine, certificate and reduction tests pass.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

The engine now learns what changed from a forward change feed in WorkingGraph (working/feed.rs) that undo never writes. It trusts residues only under a history token, which changes when undo takes back delivered changes, and created-edge endpoint records are tied to a per-edge generation. changes_since is gone; moves_since keeps the D19 listing. Heuristic results are byte-identical.

Validation:

- just check (Rust portion; Python and C++ via just python cpp after a uv sandbox block in the verifier), just msrv, git diff --check; verifier gpt-6.1-sol pass with no findings; new tests fail on deliberately broken token, generation and truncation logic.
