+++
schema_version = 1
id = "network-024"
key = "promote-spectral"
area = "network"
status = "done"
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

- [x] A clean run of the PageRank, eigenvector, Katz and HITS manifests gives lines with `dirty` false and no contradiction.
- [x] Each of those solvers' entries in `algorithms.toml` is at preview, and its page states the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check network --format json`.

## Result

Promoted PageRank, eigenvector, Katz and HITS centrality to preview: algorithms.toml entries at preview, benchmark manifest comments updated, and each documentation page gives its maturity and measured results with their commit.

Validation:

- Clean manifest runs gave dirty false with no contradiction; git diff --check clean; zdev check --format json ok; cargo test -p campion --test registry passed 8 of 8. Docs and metadata only, so per repository guidance git diff --check suffices in place of just rust.
