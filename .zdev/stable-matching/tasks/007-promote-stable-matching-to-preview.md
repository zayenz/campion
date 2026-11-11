+++
schema_version = 1
id = "stable-matching-007"
key = "promote-stable"
area = "stable-matching"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["stable-matching-003", "stable-matching-004", "stable-matching-006"]
+++
# Promote stable matching to preview

## Outcome

Gale-Shapley, stable roommates and optimal stable matching are preview algorithms: their results are recorded, `algorithms.toml` says so, and `campion-stable-matching` is published with the facade.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of `benchmarks/stable-matching-gale-shapley.toml`, `benchmarks/stable-matching-roommates.toml` and `benchmarks/stable-matching-optimal.toml` gives lines with `dirty` false and no contradiction.
- [ ] `stable.gale_shapley`, `stable.roommates` and `stable.optimal` have preview entries in `algorithms.toml`, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `campion-stable-matching` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check stable-matching`.
