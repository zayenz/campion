+++
schema_version = 1
id = "graph-095"
key = "closure-generic-cost"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Record campion_graph::closure as a deliberate exact-i64 exception

## Outcome

`docs/conventions.md` records `campion_graph::closure` as a deliberate exact-`i64` exception, with its reason and the condition for generalising it, instead of as an early-family deviation awaiting a fix.

## Context

The task first asked to make `maximum_weight_closure` and `MaximumClosure` generic over `Cost`. The external review of 2026-12-12 showed that a generic signature alone does not carry the module's correctness arguments, and the graph brief now keeps closure exact `i64` until a second numeric use exists (decided 2026-12-12 after the external review). `maximum_weight_closure` (`crates/campion-graph/src/closure.rs:133–157`) refuses weights of magnitude `i64::MAX` and relies on the flow range rule: with T the total of the weight magnitudes, 4T stays below `i64::MAX`. `densest_subgraph` (`closure.rs:177–200`) scales node and edge counts into integral weights and compares the cut value exactly with `candidate_nodes * edge_count`, which floating-point weights would break. Today `docs/conventions.md` lists the module under "Known deviations" as "Fixed cost type", among the deviations that early families left behind.

## Boundaries

- Change `docs/conventions.md` and, if it helps the reader, one sentence of the module documentation in `closure.rs`. Change no code.

## Done when

- [x] `docs/conventions.md` describes `campion_graph::closure` as a deliberate exact-`i64` exception, says why (checked magnitude sums and the exact integral scaling of the densest-subgraph search), and names the condition for revisiting it: a second caller that needs another numeric type.

## Validation

- Run `git diff --check`.

## Result

Recorded exact i64 closure as a deliberate exception in docs/conventions.md, giving why maximum_weight_closure and densest_subgraph stay on i64 and when to revisit the choice.

Validation:

- git diff --check exited 0
- Independent verification passed against snapshot Wd4627ea89c2fa20f
