+++
schema_version = 1
id = "pbqp-036"
key = "decision-reasons"
area = "pbqp"
status = "done"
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

- [x] Reasons for propagated removals can represent several antecedents, the inference order or version, and the cutoff and assumption scope.
- [x] A focused test keeps reason evidence across parent undo or drop and created-edge id reuse, and still reads the original eliminated domain or derived matrix.
- [x] Only actual decision boundaries establish decision levels; fork and materialisation checkpoints do not, and batched replay starts a new local history without claiming the original levels.
- [x] Heuristic results stay byte-identical (`tests/heuristic_results.rs`), and the existing engine, certificate and observer tests pass.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Removal events carry a never-reused InferenceId and an Explanation (new working/explanation.rs): Decision, Assumption, InfiniteUnary, InfiniteSupport (partner, its antecedent options at finite cost with the removed option, lasting edge evidence) and Bound; Explanation::scope gives the step's direct guard (cutoff, is_assumed), with the transitive join over antecedents left to a later log. Setup edges are lasting handles; created edges are held by Arc and record an immutable Origin (eliminated node, its domain at elimination, derived_at), so a kept explanation (into_owned) survives undo, id reuse, fork and dropping the graph. Explanations are built only for active observers; NoObserver removals just stamp the id, and engine, trail, feed and heuristic behaviour are unchanged. SearchState has DecisionLevel { history, depth }: only apply opens a level; checkpoints and propagation keep it, undo restores it, fork and batched replay start a new local history at depth 0. The search module documents decision levels and that future full-path nogoods need cutoff and assumption guards. No implication graph, analyser or nogood storage.

Validation:

- just check (just rust; just python cpp: 503 Python tests, ctest 6/6); just msrv (1.88)
- tests/heuristic_results.rs and fixtures byte-identical
- zdev check pbqp; git diff --check
- planner claude-opus-5-5 high; verifier gpt-6.1-sol pass with no findings
