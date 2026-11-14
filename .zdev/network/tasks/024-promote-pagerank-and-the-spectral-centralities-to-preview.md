+++
schema_version = 1
id = "network-024"
key = "promote-spectral"
area = "network"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["network-012", "network-013", "network-014", "network-015", "network-017"]
+++
# Promote PageRank and the spectral centralities to preview

## Outcome

PageRank, eigenvector centrality, Katz centrality and HITS are preview algorithms with recorded results.

## Context

Split from `network-017`, which now promotes the distance measures and publishes the crate. Read "Benchmarking" and "Maturity" in `docs/architecture.md`. Run each manifest from a clean checkout, writing the output to `target/`. If a gate is not met, fix the gap or report it, rather than lowering the gate. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [ ] A clean run of the PageRank, eigenvector, Katz and HITS manifests gives lines with `dirty` false and no contradiction.
- [ ] Each of those solvers' entries in `algorithms.toml` is at preview, and its page states the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check network --format json`.
