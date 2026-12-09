+++
schema_version = 1
id = "flow-012"
key = "rename-bipartite-outcome"
area = "flow"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Rename campion_flow::bipartite::Outcome to avoid shadowing campion_core::Outcome

## Outcome

campion_flow::bipartite uses a distinct result enum name so importing campion_core::Outcome alongside campion_flow::bipartite never collides.

## Context

docs/conventions.md notes that campion_flow::bipartite::Outcome (crates/campion-flow/src/bipartite.rs) shadows campion_core::Outcome. Renaming it (for example to BipartiteOutcome or SolutionOutcome) restores the convention that Outcome refers exclusively to campion_core::Outcome.

## Boundaries

- Update all Rust callers, facade re-exports, bindings, tests, and docs/conventions.md.
- Do not change the solver behaviour, witness types, or error variants.

## Done when

- [ ] campion_flow::bipartite::Outcome is renamed across crates/campion-flow, crates/campion, bindings, and tests.
- [ ] docs/conventions.md removes the bipartite::Outcome deviation.
- [ ] Rust, Python, and C++ checks pass.

## Validation

- just check
