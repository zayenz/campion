+++
schema_version = 1
id = "structure-022"
key = "release-scope"
area = "structure"
status = "done"
complexity = "standard"
priority = "low"
blocked_by = []
+++
# Decide the scope of a first release

## Outcome

The brief records which crates and packages a first 0.1.0 release contains, and tasks exist for its steps.

## Context

Nothing in any area leads to a release: the version is 0.0.0, there is no changelog although ADR 0007 names one, and no algorithm is stable. AGENTS.md asks for proportionate release work. Known blockers in the tree: internal dependencies are path-only and crates.io needs a `version` on each; `campion-cli` depends non-optionally on five `publish = false` families and the facade optionally, so neither can be published before them; there is no wheel workflow. The user decides whether to release at all now, which families are in, and whether crates.io, PyPI and the C++ archive all ship. The names `campion` and `campion-*` were free on crates.io and PyPI on 2026-11-14. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The brief has a Release section with the user's decisions.
- [x] Tasks for the chosen steps are imported, or the brief says that no release is planned yet and when to revisit.

## Validation

- Run `zdev check structure --format json`.

## Result

The structure brief has a Release section with the user's decision of 2026-11-23: no release is planned yet; a first release can follow once the pbqp area reports its solver done, and its timing is not important. Scope (families, packages, crates.io, PyPI, the C++ archive) is revisited then, and the known publishing blockers get tasks at that point. The non-goal on publishing now points at that revisit.

Validation:

- zdev check structure ok; git diff --check clean; independent verifier PASS (its two wording suggestions applied).
