+++
schema_version = 1
id = "graph-096"
key = "weighted-blossom-zero-alloc-duals"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Make WeightedMatchingWorkspace::duals zero-allocation

## Outcome

WeightedMatchingWorkspace exposes duals by borrowing workspace-owned buffers (or filling caller buffers) without heap-allocating a fresh Duals<C> on each call.

## Context

docs/conventions.md documents that WeightedMatchingWorkspace::duals (crates/campion-graph/src/matching/weighted_blossom.rs) allocates a new Duals<C> on every call, breaking the zero-allocation embeddable workspace contract required for tight solver loops.

## Boundaries

- Keep WeightedInstance dual verification intact and avoid regressing weighted blossom runtime.
- If an owned Duals<C> conversion is still convenient for one-shot callers, keep it separate from the borrowing workspace accessor.

## Done when

- [ ] WeightedMatchingWorkspace maintains reusable dual storage cleared/updated during solve and returns a borrowed view without heap allocation after the first solve.
- [ ] An allocation-counting test confirms repeated solve + dual inspection performs zero heap allocations once warmed up.
- [ ] docs/conventions.md removes the WeightedMatchingWorkspace::duals allocation caveat.

## Validation

- cargo test -p campion-graph --locked
- just rust
