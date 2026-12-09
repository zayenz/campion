+++
schema_version = 1
id = "graph-095"
key = "closure-generic-cost"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Make campion_graph::closure generic over Cost

## Outcome

campion_graph::closure::maximum_weight_closure accepts generic Cost weights (matching other weighted graph algorithms) instead of hardcoding i64.

## Context

docs/conventions.md lists campion_graph::closure (crates/campion-graph/src/closure.rs) as a deviation because maximum_weight_closure and MaximumClosure are hardcoded to i64 instead of generic over campion_core::Cost (or integer cost types). Generalising it removes the last i64-only weighted algorithm API in campion-graph.

## Boundaries

- Preserve exact arithmetic and overflow checks (ClosureError::Overflow) for integer cost types; keep densest_subgraph exact.
- Update CLI, bindings (if exposed), tests, and docs/conventions.md.

## Done when

- [ ] maximum_weight_closure and MaximumClosure are generic over the appropriate campion_core cost trait without losing overflow protection.
- [ ] Tests exercise i64 and at least one additional cost type (such as i128 or f64 if supported).
- [ ] docs/conventions.md removes the closure i64-only deviation.

## Validation

- cargo test -p campion-graph --locked
- just check
