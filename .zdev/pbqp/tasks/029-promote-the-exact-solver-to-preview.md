+++
schema_version = 1
id = "pbqp-029"
key = "promote-exact"
area = "pbqp"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-028"]
+++
# Promote the exact solver to preview

## Outcome

`pbqp.dfs_bab` is registered at preview with recorded results.

## Context

Follow the precedent: `path-search-006` (`.zdev/path-search/tasks/006-promote-path-search-to-preview.md`) and the Maturity and Benchmarking sections of `docs/architecture.md`. ADR 0009 needs one manifest per solver id. Run each manifest from a clean checkout, writing results to `target/`; results are evidence and are not committed, and the documentation page states the figures and their commit. If a gate is not met, fix the gap or report it rather than lowering the gate. The S2 exit criterion in `.zdev/pbqp/brief.md` also asks for the toulbar2 gap baseline, which the toulbar2-crosscheck task recorded.

## Boundaries

- Do not commit benchmark result files.

## Done when

- [ ] A clean run of each exact manifest gives lines with `dirty` false and no contradiction.
- [ ] `pbqp.dfs_bab` has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and a `docs/algorithms/` page states the measured figures and the toulbar2 baseline.

## Validation

- Run `just check`.
- Run `zdev check pbqp`.
