+++
schema_version = 1
id = "pbqp-025"
key = "search-state"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["pbqp-024", "pbqp-032", "pbqp-033"]
+++
# Add decisions, the search state and replay

## Outcome

Explicit decisions and an owned `SearchState` exist for search strategies to use: propagation that ends stable, failed or partial, checkpoints scoped to one state's history, guarded batched replay scoped to its cutoff and assumptions, and the cost queries search needs.

## Context

D17 was settled on 2026-11-09. Read D17, D18 and D19 in `.zdev/pbqp/brief.md`, then §5.1, §5.4 and §5.5 of [state restoration](../background/state-restoration.md), which hold the contracts this task implements; §1 of [search and state](../background/search-and-state.md) explains decisions as constraints.

Decisions are constraints, `Assign(node, option)` and `Remove(node, option)`, never branch indices; assumptions are decisions applied at the root. Paths never record eliminations. Replay applies all decisions and then runs propagation once, so it may legitimately reach a state incomparable with the one incremental search reached; only determinism and soundness are required.

The engine change feed with its history token, and flat Δ and unary storage, land first in their own tasks; build on them. Today the engine drops unfinished queued work and permits another run after a limit (`crates/campion-pbqp/src/propagation.rs`, around lines 147–152), so a three-way result alone does not enforce the partial-state contract. The throwaway prototype on branch `t3/28f6ca25` (`working/probe2.rs`) has a replay guard that skips decisions on eliminated nodes; that is not the target, since replay must retreat instead. Certificates still return `None` when created edges exist; do not add an RII certificate system.

## Boundaries

- Do not build a search strategy, the path-prefix store or the open-node record, or combine a stored bound with replay's c₀; D17 builds those with their first consumer in S3 or S5.
- The complete fork, the conflict-analysis reason interfaces, the shared incumbent and trail packing are separate tasks.
- No generic restoration-policy trait.

## Done when

- [x] Replaying the same path twice with the same UB gives identical states.
- [x] A replayed state is sound: it keeps every assignment consistent with the path that costs less than UB (checked by brute force), and its certificate passes the independent check where certificates are supported.
- [x] When a decision on a path targets a node that replay finds already eliminated, replay retreats to an ancestor where every remaining target is live and never skips the decision. Focused brute-force checks cover changed cutoffs and retreat after a midpoint reduction, including RII and created edges, and confirm that every reconstructed assignment satisfies the full saved path.
- [x] Reuse of a state respects its instance, path, assumptions and pruning cutoff: tightening the cutoff stays sound, while relaxing it or changing assumptions rebuilds from a compatible ancestor or is rejected. f64 comparisons keep the configured tolerance and normalised scale.
- [x] `undo_to` a checkpoint restores the state exactly for i64 and f64 costs, and a checkpoint invalidated by undoing past it or by a different history is rejected even when the trail length matches.
- [x] Propagation reports stable, failed or partial. Stable and failed states may be checkpointed. After a partial result, `SearchState` permits only undo to a valid earlier checkpoint; apply, replay, further propagation and checkpoint are rejected. A focused step-limit test shows the restriction and recovery by undo.
- [x] The state exposes per-value child bounds c₀ + c̃ᵢ(a) and an exact `prefix_cost` of the explicitly assigned part, kept separate from c₀; a small enumerated case where propagation raises c₀ shows the two are not conflated.
- [x] Removals made directly by one decision share its `DecisionId`, and kernel events emitted during replay are marked as recomputation for observers.
- [x] `SearchState` is `Send` for i64 and f64 costs, checked at compile time.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added crate-private campion-pbqp::search with Decision (Assign/Remove) and SearchState, which owns graph, engine and trail and offers apply, propagate (Stable/Failed/Partial), checkpoint, undo_to, guarded batched replay, child_bound and prefix_cost. A status machine allows only undo after a partial result; checkpoints carry an Arc owner and never-reused serials, so abandoned or foreign handles are rejected at equal trail length. Replay picks the deepest stable compatible checkpoint whose remaining targets are live, retreats or rebuilds from the root and never skips a decision; it distrusts residual supports so f64 replay is deterministic. Kernel: DecisionId in Reason::Decision and Event::is_recomputation. Open note: incremental undo then propagate can still differ from an undo-free run at f64 rounding level (pre-existing; soundness unaffected).

Validation:

- just check (Rust; Python and C++ via just python cpp after a uv sandbox block in the verifier), just msrv, git diff --check, zdev check; heuristic results byte-identical; search proptests stressed at 5000-20000 cases; deliberate breaks caught; verifier gpt-6.1-sol pass with no findings.
