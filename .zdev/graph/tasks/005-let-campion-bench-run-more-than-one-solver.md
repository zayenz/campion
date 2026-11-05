+++
schema_version = 1
id = "graph-005"
key = "bench-solvers"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Let campion-bench run more than one solver

## Outcome

A manifest names the solver it runs, so `campion-bench` is no longer tied to the PBQP brute-force solver.

## Context

`crates/campion-bench` hard-wires `campion_pbqp::runner::BruteForce` in `main.rs`, the `Uniform` generator in `manifest.rs`, the `.pbqp` writer in `cache.rs`, PBQP's `Assignment` in `record.rs`, and PBQP's `BuildError` in `BenchError::Generate`. This is a prefactor for the second family. Read ADR 0009 and "Benchmarks" in the [brief](../brief.md): a manifest names one solver. Keep the behaviour for PBQP: `benchmarks/pbqp-generated.toml` gains only the new field, and its checksums and known values do not change.

## Boundaries

- Add no generic solver abstraction beyond what dispatch needs.

## Done when

- [ ] A manifest states a solver id, and `campion-bench` refuses an unknown or missing id with a clear error.
- [ ] Adding a solver means adding one match arm and, if needed, a generator source, as a comment in the crate explains.
- [ ] `just bench` on the PBQP manifest matches `benchmarks/results/pbqp-generated.jsonl` in status, cost, certificate and instance `sha256` on every line.
- [ ] ADR 0009 and "Benchmarking" in `docs/architecture.md` describe the new field.

## Validation

- Run `just rust`.
- Run `just bench`.
