+++
schema_version = 1
id = "network-017"
key = "promote-network"
area = "network"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["network-005", "network-006", "network-007", "network-008", "network-022"]
+++
# Promote the distance measures to preview

## Outcome

The distance solvers of `campion-network` (diameter, eccentricities, closeness and betweenness) are preview algorithms: their results are recorded, `algorithms.toml` says so, and the crate is published and a facade default.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. The oracle `network.brute_force` stays experimental and is not promoted or bound. Since 2026-11-14 the family is promoted per finished group: `network-023` promotes Louvain and Leiden and `network-024` the spectral centralities. Run the distance solvers' `benchmarks/network-*.toml` manifests from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of each distance manifest gives lines with `dirty` false and no contradiction.
- [x] Each distance solver has a preview entry, the oracle `network.brute_force` stays experimental, in `algorithms.toml`, each module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `campion-network` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `just crosscheck`.
- Run `zdev check network --format json`.

## Result

Promoted the network distance solvers (diameter, weighted diameter, eccentricities, closeness, betweenness) to preview: algorithms.toml entries at preview with the brute-force oracle left experimental, campion-network published and a facade default, README and documentation pages updated with the measured figures, and the distance manifests point to those pages.

Validation:

- just rust passed, including rustdoc with -D warnings
- zdev check --format json reported ok
- git diff --check was clean
- Independent verification of snapshot W6375e3b7296ee0d8 passed with no findings
