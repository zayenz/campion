+++
schema_version = 1
id = "structure-027"
key = "limits-nodes-semantics"
area = "structure"
status = "open"
complexity = "standard"
priority = "normal"
blocked_by = []
+++
# Unify Limits::nodes and heuristic iteration accounting across families

## Outcome

Every family crate follows one documented rule for how Limits::nodes and Statistics::nodes relate to search nodes versus heuristic iterations.

## Context

docs/conventions.md documents a cross-family conflict: scheduling heuristics count iterations as Limits::nodes, whereas clustering ignores Limits::nodes in favour of Options::max_iterations while still reporting iterations in statistics.nodes. Choosing one rule (either a unified budget/statistics contract or a separate iteration limit in campion-core) requires a design decision across families.

## Boundaries

- Keep run-record JSON schema compatibility or bump schema version cleanly if fields change.
- Update affected family docs and docs/conventions.md once the rule is implemented.

## Done when

- [ ] One cross-family rule for Limits::nodes, iteration caps, and Statistics::nodes is chosen and recorded in docs/conventions.md (and an ADR if campion-core changes).
- [ ] Scheduling, clustering, and other iterative families implement the chosen rule consistently.
- [ ] Unit tests verify limit enforcement and reported statistics under the unified rule.

## Validation

- cargo test --workspace --locked
- just rust
