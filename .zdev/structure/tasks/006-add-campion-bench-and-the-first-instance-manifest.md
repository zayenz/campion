+++
schema_version = 1
id = "structure-006"
key = "bench"
area = "structure"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["structure-002"]
+++
# Add campion-bench and the first instance manifest

## Outcome

`campion-bench` runs solvers through `campion-runner` over a TOML instance manifest, fetches instances into a local cache, verifies checksums and writes JSON-lines run records.

## Context

Read "Benchmarking" in `docs/architecture.md`, ADR 0009, and the Evaluation section of `.zdev/pbqp/brief.md`. The first manifest goes in `benchmarks/`. A URL entry gives the source URL, checksum and known optimum or best bound. Only brute force exists, so the first manifest uses generated entries, as the area brief settles. A generated entry records the generator, parameters, seed and checksum, materialises into the local cache and verifies its checksum. Add that form to `docs/architecture.md` and ADR 0009.

## Boundaries

- Instances are fetched and never committed, apart from tiny test fixtures.
- Benchmarks stay out of ordinary CI, and `just check` must not need the network for them.

## Done when

- [x] A test runs the harness offline over a fixture manifest with a `file://` URL entry and a generated entry, and checks the JSON-lines output.
- [x] A checksum mismatch fails the run with a clear error.
- [x] A result that contradicts a manifest's known optimum is reported.
- [x] Each record also holds the commit and hardware that the PBQP Evaluation section requires.
- [x] A `just` recipe runs the first manifest.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the unpublished campion-bench binary, the first generated instance manifest and just bench. The harness verifies every checksum before solving, then prints one JSON line per entry with the run record, commit, hardware, known value and any contradiction.

Validation:

- just check, just msrv, just bench (six entries optimal, exit 0), zdev check structure and git diff --check passed; independent verifier passed on snapshot W7dd078a860103573.
