+++
schema_version = 1
id = "structure-029"
key = "solver-id-prefixes"
area = "structure"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Document the short solver id prefixes and path-search's lean default as decisions

## Outcome

`docs/conventions.md` states that `project.*`, `machine.*` and `stable.*` are the documented, stable solver id prefixes of their families, and that `campion-path-search` deliberately has no default `formats` feature. Neither appears as an undocumented deviation any more. No solver id, crate feature or manifest changes.

## Context

`docs/conventions.md` says solver ids follow `<family>.<algorithm>` with `<family>` the crate name without `campion-`, and lists under "Known deviations" that `campion-stable-matching` uses `stable.*`, `campion-project-scheduling` uses `project.*` and `campion-machine-scheduling` uses `machine.*`. The CLI uses the verbs `stable-matching`, `project` and `machine`.

Decision, 2026-12-12 after the external review: keep the three prefixes. Renaming them would force every manifest, run record and comparison script to change without improving a result. The criterion for a new solver id is whether the algorithm or its result contract changed, not its family slug.

`campion-path-search` also deviates from the features table in `docs/conventions.md`, which makes `formats` a default feature: its `Cargo.toml` has no `default`. `campion-flow`, `campion-network` and `campion-project-scheduling` depend on it with default features, so giving it a default `formats` would pull Iris into all three. Record the lean default as intended; a later change would first set `default-features = false` in those consumers.

## Boundaries

- Documentation only. No id renames, no `Cargo.toml` changes, and the problem-specific CLI verbs stay.

## Done when

- [x] The solver id rule in `docs/conventions.md` names the family slugs `stable`, `project` and `machine` as the documented exceptions to the crate-name rule, and the "Known deviations" entry for prefixes is gone.
- [x] `docs/conventions.md` records that `campion-path-search` has no default features on purpose, and what a consumer must change before that default can change.

## Validation

- `git diff --check`

## Result

Recorded the short solver id slugs stable, project and machine as deliberate exceptions to the crate-name rule, with the rule that a solver gets a new id only when its algorithm or result contract changes, and moved path-search's lean default features from known deviations to deliberate exceptions with the consumer change required before formats can become a default.

Validation:

- git diff --check clean; independent verifier PASS (facts checked against algorithms.toml and Cargo manifests).
