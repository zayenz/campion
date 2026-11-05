+++
schema_version = 1
id = "structure-005"
key = "registry"
area = "structure"
status = "done"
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

- [x] The registry lists brute force with all required fields.
- [x] The test fails if an entry names a module that does not exist or has an unknown maturity level, and a test demonstrates this.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added algorithms.toml with the brute-force entry at experimental, and a registry test in the facade. Module paths are compiler-checked, so a missing or unlisted module, an unknown maturity level or an empty source fails. A review found the first source-text check accepted modules that did not exist, so it was replaced.

Validation:

- just check, just msrv, cargo test -p campion with and without the pbqp feature, zdev check structure and git diff --check passed; independent recheck passed on snapshot W8f910c30209c4561 after one correction.
