+++
schema_version = 1
id = "structure-005"
key = "registry"
area = "structure"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-003", "structure-001"]
+++
# Add the algorithm registry and its consistency test

## Outcome

`algorithms.toml` at the repository root lists the brute-force solver, and a test fails when the registry and the code disagree.

## Context

Read "Maturity" in `docs/architecture.md` and ADR 0006. An entry has an identifier, family, module path, maturity level and source. The brute-force solver starts as experimental. It is its own oracle, so the checker and fixtures with known optima meet its entry requirement, and it stays at its oracle module path, as the area brief settles. Put the test where the simplest check of real module paths is possible.

## Boundaries

- Build no tooling beyond the one test.

## Done when

- [ ] The registry lists brute force with all required fields.
- [ ] The test fails if an entry names a module that does not exist or has an unknown maturity level, and a test demonstrates this.

## Validation

- Run `just check`.
- Run `just msrv`.
