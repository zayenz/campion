+++
schema_version = 1
id = "structure-004"
key = "facade"
area = "structure"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["pbqp-003"]
+++
# Add the campion facade crate

## Outcome

A new `campion` crate re-exports `campion-pbqp` as `campion::pbqp` behind a Cargo feature.

## Context

Read the crate table in `docs/architecture.md`. Note the maturity rule that a family stays unpublished until it has a preview algorithm, and that the facade's default features enable the published families. `campion-pbqp` becomes a default in the task that promotes brute force, so the feature is off by default here.

## Boundaries

- Re-export only. Add no logic.

## Done when

- [ ] A doctest reaches the PBQP builder through `campion::pbqp` with the feature on.
- [ ] The crate builds with default features.

## Validation

- Run `just check`.
- Run `cargo test -p campion --features pbqp`.
