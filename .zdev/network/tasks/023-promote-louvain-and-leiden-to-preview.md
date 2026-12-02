+++
schema_version = 1
id = "network-023"
key = "promote-communities"
area = "network"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["network-010", "network-011", "network-017"]
+++
# Promote Louvain and Leiden to preview

## Outcome

Louvain and Leiden are preview algorithms with recorded results.

## Context

Split from `network-017`, which now promotes the distance measures and publishes the crate, so that a finished group does not wait for the whole family. The modularity evaluator and partition comparison of `network-009` are building blocks with no registry entry. Read "Benchmarking" and "Maturity" in `docs/architecture.md`. Run each manifest from a clean checkout, writing the output to `target/`. If a gate is not met, fix the gap or report it, rather than lowering the gate. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] A clean run of the community manifests gives lines with `dirty` false and no contradiction.
- [x] Each community solver's entry in `algorithms.toml` is at preview, and its page states the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check network --format json`.

## Result

Promoted Louvain and Leiden to preview with measured results on their pages at commit 0f7c0bb6

Validation:

- campion-bench runs of network-louvain.toml and network-leiden.toml from a clean clone at 0f7c0bb6: all results feasible, clean commit, costs and community counts match the pages
- just rust passed
- zdev check network --format json returned ok
- git diff --check clean
