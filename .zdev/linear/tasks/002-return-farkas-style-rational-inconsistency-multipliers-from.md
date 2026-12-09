+++
schema_version = 1
id = "linear-002"
key = "elimination-farkas-multipliers"
area = "linear"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Return Farkas-style rational inconsistency multipliers from EliminationWorkspace

## Outcome

When EliminationWorkspace finds a linear system inconsistent over the rationals, it produces exact row multipliers certifying 0 = 1 without extra heap allocation on repeated solves.

## Context

docs/conventions.md notes that campion_linear::EliminationWorkspace reports an Inconsistent outcome without Farkas-style inconsistency multipliers, leaving embedded hosts (such as LCG constraint solvers) unable to independently verify or extract minimal explanations for rational infeasibility.

## Boundaries

- Maintain exact fraction-free arithmetic and checked i128 overflow handling.
- Keep the workspace reusable with zero heap allocations after warmup.

## Done when

- [ ] EliminationWorkspace records exact row combination multipliers during elimination and exposes a rational inconsistency certificate when a system is inconsistent.
- [ ] An independent checker verifies that the linear combination of original equations cancels all variable coefficients and leaves a non-zero right-hand side.
- [ ] Property/unit tests cover consistent, inconsistent, and overflow cases, and docs/conventions.md is updated.

## Validation

- cargo test -p campion-linear --locked
- just rust
