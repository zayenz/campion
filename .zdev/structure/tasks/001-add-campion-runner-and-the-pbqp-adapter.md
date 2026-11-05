+++
schema_version = 1
id = "structure-001"
key = "runner"
area = "structure"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["pbqp-003", "pbqp-004"]
+++
# Add campion-runner and the PBQP adapter

## Outcome

A new `campion-runner` crate defines the adapter trait and the versioned JSON run record, opens and decompresses instance files, and `campion-pbqp` implements the adapter behind its `runner` feature.

## Context

Read "Runner and command line" in `docs/architecture.md` and ADR 0002. The adapter takes an instance in and gives an outcome, statistics and a certificate out. Only the brute-force solver exists at this point. Keep the trait to what the runner needs rather than a general `Solver` abstraction.

## Boundaries

- Do not add a `Solver` trait to family APIs.

## Done when

- [x] A test runs the brute-force solver on a `.pbqp` fixture through the adapter and gets a run record.
- [x] Gzip, xz and zstd copies of the same fixture give the same result.
- [x] The run record carries a schema version and documents and tests instance identity, solver configuration and seed, status, cost and bound, statistics and elapsed time, and it defines how missing and infinite values are encoded.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added campion-runner with the Adapter trait, run entry point, gzip, xz and zstd file opening and the schema-version-1 JSON run record, and a BruteForce adapter in campion-pbqp behind the runner feature.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; cargo check -p campion-pbqp --no-default-features --features runner; zdev check structure; git diff --check; independent verifier pass on snapshot W509d4c7cf1beb077
