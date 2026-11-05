+++
schema_version = 1
id = "structure-004"
key = "facade"
area = "structure"
status = "done"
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

- [x] A doctest reaches the PBQP builder through `campion::pbqp` with the feature on.
- [x] The crate builds with default features.

## Validation

- Run `just check`.
- Run `cargo test -p campion --features pbqp`.

## Result

Added the campion facade crate, which re-exports campion-pbqp as campion::pbqp behind a pbqp feature that is off by default. just rust now runs the facade's doctest with the feature on, and the campion-cli binary skips rustdoc to avoid an output collision with the library.

Validation:

- just check, cargo test -p campion --features pbqp (doctest ran and passed), cargo build -p campion, just msrv, zdev check structure and git diff --check passed; independent verifier passed on snapshot W1a16848df2844dd5.
