+++
schema_version = 1
id = "structure-003"
key = "testkit"
area = "structure"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-003"]
+++
# Add campion-testkit from the PBQP test helpers

## Outcome

`campion-testkit` holds the seeded random-number conventions, proptest helpers and differential-testing harness, and `campion-pbqp`'s tests use it.

## Context

Read "Testing" in `docs/architecture.md`. Move what the PBQP tests already do into this crate, so that it starts with one real consumer. It is unpublished and development-only.

## Boundaries

- Move only helpers that a second family could use. PBQP generators stay in `campion-pbqp`.
- Do not add external-solver subprocess support, which is tier 2.

## Done when

- [ ] `campion-pbqp` tests use `campion-testkit` as a dev-dependency.
- [ ] A failing property test prints a seed that reproduces it.
- [ ] The crate has `publish = false`.

## Validation

- Run `just check`.
- Run `just msrv`.
