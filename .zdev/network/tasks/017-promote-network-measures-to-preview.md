+++
schema_version = 1
id = "network-017"
key = "promote-network"
area = "network"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["network-005", "network-006", "network-007", "network-008", "network-010", "network-011", "network-012", "network-013", "network-014", "network-015"]
+++
# Promote network measures to preview

## Outcome

Every `campion-network` solver is a preview algorithm: its results are recorded, `algorithms.toml` says so, and the crate is published and a facade default.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. The oracle `network.brute_force` stays experimental and is not promoted or bound. Run every `benchmarks/network-*.toml` manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of every network manifest gives lines with `dirty` false and no contradiction.
- [ ] Each solver except the oracle `network.brute_force`, which stays experimental, has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `campion-network` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `just crosscheck`.
- Run `zdev check network --format json`.
