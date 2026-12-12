+++
schema_version = 1
id = "flow-012"
key = "rename-bipartite-outcome"
area = "flow"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Rename campion_flow::bipartite::Outcome to BipartiteOutcome

## Outcome

`campion_flow::bipartite::Outcome` is renamed `BipartiteOutcome`, so importing `campion_core::Outcome` beside `campion_flow::bipartite` never collides.

## Context

`docs/conventions.md` lists `campion_flow::bipartite::Outcome` (`crates/campion-flow/src/bipartite.rs:91`) as a deviation because it shadows `campion_core::Outcome`. The C++ bridge already calls the generated types `Int64BipartiteOutcome` and `Float64BipartiteOutcome`, so `BipartiteOutcome` matches the name users of the bindings see. This is opportunistic cleanup (decided 2026-12-12 after the external review): take it when touching `bipartite.rs` for other work.

## Boundaries

- Update all Rust callers, facade re-exports, bindings, tests, and docs/conventions.md.
- Do not change the solver behaviour, witness types, or error variants.

## Done when

- [ ] `campion_flow::bipartite::Outcome` is renamed `BipartiteOutcome` across `crates/campion-flow`, `crates/campion`, the bindings, and tests.
- [ ] docs/conventions.md removes the bipartite::Outcome deviation.
- [ ] Rust, Python, and C++ checks pass.

## Validation

- just check
