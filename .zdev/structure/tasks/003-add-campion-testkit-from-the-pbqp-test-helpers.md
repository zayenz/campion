+++
schema_version = 1
id = "structure-003"
key = "testkit"
area = "structure"
status = "done"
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

- [x] `campion-pbqp` tests use `campion-testkit` as a dev-dependency.
- [x] A failing property test prints a seed that reproduces it.
- [x] The crate has `publish = false`.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the unpublished campion-testkit crate with the proptest configuration and differential checks moved out of the PBQP tests, which now use it as a dev-dependency. A failing property test prints a cc seed that replays the failure.

Validation:

- just check, just msrv, zdev check structure and git diff --check passed; independent verifier passed on snapshot W919c6012eebb26f4 and confirmed seed replay in a throwaway copy.
