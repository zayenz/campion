+++
schema_version = 1
id = "pbqp-036"
key = "decision-reasons"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-025"]
+++
# Add scoped reasons for conflict-analysis readiness

## Outcome

Removal reasons can name several antecedents with their inference order and cutoff and assumption scope, keep their evidence alive, and decision levels are defined, so a levelled implication log can attach later.

## Context

D17 (settled 2026-11-09) settles the conflict-analysis interfaces now and leaves learning to later research. Read D17 and D19 in `.zdev/pbqp/brief.md` and §3.5 and §5.6 of [state restoration](../background/state-restoration.md), which hold the contract. Today `working/events.rs` has only `InfiniteUnary`, `InfiniteSupport { edge }`, `Bound { top }` and a payload-free `Decision`, and `WorkingGraph::remove_option` emits the reason but trails only the node and option (`crates/campion-pbqp/src/working.rs`, around lines 558–575). A reusable edge index alone cannot preserve evidence after undo and id reuse. pbqp-025 adds `DecisionId` for direct decision removals.

## Boundaries

- Do not build an implication graph, a 1UIP analyser, or nogood generation or storage.
- Document that future full-path nogoods need cutoff and assumption guards.

## Done when

- [ ] Reasons for propagated removals can represent several antecedents, the inference order or version, and the cutoff and assumption scope.
- [ ] A focused test keeps reason evidence across parent undo or drop and created-edge id reuse, and still reads the original eliminated domain or derived matrix.
- [ ] Only actual decision boundaries establish decision levels; fork and materialisation checkpoints do not, and batched replay starts a new local history without claiming the original levels.
- [ ] Heuristic results stay byte-identical (`tests/heuristic_results.rs`), and the existing engine, certificate and observer tests pass.

## Validation

- Run `just check`.
- Run `just msrv`.
