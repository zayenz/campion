+++
schema_version = 1
id = "flow-007"
key = "promote-flow"
area = "flow"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = ["flow-003", "flow-005", "flow-006"]
+++
# Promote min-cost flow to preview

## Outcome

SSP, network simplex and the Chinese postman are preview algorithms: their results are recorded, `algorithms.toml` says so, and `campion-flow` is published with the facade.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of `benchmarks/flow-ssp.toml`, `benchmarks/flow-network-simplex.toml` and `benchmarks/flow-chinese-postman.toml` gives lines with `dirty` false and no contradiction.
- [x] `flow.ssp`, `flow.network_simplex` and `flow.chinese_postman` have preview entries in `algorithms.toml`, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `campion-flow` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check flow`.

## Result

Promoted SSP, network simplex and the Chinese postman to preview: recorded clean benchmark figures with their commit in the documentation pages, added preview entries to algorithms.toml with registry module checks, removed publish = false from campion-flow and added flow to the facade's default features.

Validation:

- just rust passed
- zdev check --format json returned ok
- git diff --check passed after the documentation repair
