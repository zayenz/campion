+++
schema_version = 1
id = "resource-constrained-path-001"
key = "simple"
area = "resource-constrained-path"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a simple exact elementary resource-constrained path solver

## Outcome

Rust callers can model and solve elementary resource-constrained shortest paths using a straightforward exact forward-labeling algorithm.

## Context

Read brief.md for the model and boundaries, docs/architecture.md for family conventions, crates/campion-graph/src/lib.rs for Digraph and edge IDs, crates/campion-path-search/src/single_source.rs for existing path checks and cost conventions, and campion-core for limits and outcomes. The new family does not yet exist. Keep the first solver deliberately simple; this is the reference implementation for the next task.

## Boundaries

- Implement the Rust family and minimal workspace/facade integration; defer bidirectional search, buckets and external benchmarking to later tasks.
- Do not add bindings, promotion work or a generic solver/resource-extension framework.

## Done when

- [ ] The family exposes a validated instance with source, sink, per-arc costs and nonnegative additive resources with upper budgets, plus a solution checker that recomputes cost and resource consumption.
- [ ] An independent exhaustive small-instance oracle and exact forward-labeling solver agree on optimal cost or infeasibility; labels retain sufficient visited-set state for sound elementary dominance.
- [ ] The solver supports signed costs and zero resource increments, preserves parallel-arc identity, and reports interrupted search without claiming optimality or infeasibility.
- [ ] The API can solve the same graph/resources again with changed objective costs, and a documented Rust example demonstrates modeling, solving and checking a path.
- [ ] Focused behavior coverage follows the brief, and the family is integrated into the workspace and Rust facade using existing conventions.

## Validation

- Run just check.
- Exercise the documented Rust example and the oracle comparisons described in the brief.
