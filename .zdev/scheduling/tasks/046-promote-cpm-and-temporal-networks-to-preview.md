+++
schema_version = 1
id = "scheduling-046"
key = "promote-cpm-stn"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = []
+++
# Promote CPM and temporal networks to preview

## Outcome

`project.cpm` and `project.stn` are preview algorithms with recorded results, and `campion-project-scheduling` is published with the facade.

## Context

Both solvers are done (`scheduling-003`, `scheduling-005`) with manifests `benchmarks/project-cpm.toml` and `benchmarks/project-stn.toml` and documentation pages, but `scheduling-012` promoted the whole family at once and waited on five open tasks. It now promotes the rest. Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `path-search-006` did this. Run each manifest from a clean checkout, writing the output to `target/`; results are not committed. The brief's "No α|β|γ dispatcher" asks `algorithms.toml` to record each algorithm's class: add an optional `class` key, documented in the file's header and read by `crates/campion/tests/registry.rs`. If a gate is not met, fix the gap or report it, rather than lowering the gate. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] A clean run of both manifests gives lines with `dirty` false and no contradiction.
- [x] `project.cpm` and `project.stn` have preview entries in `algorithms.toml` with their class, and the registry test passes.
- [x] `campion-project-scheduling` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and both pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check scheduling --format json`.

## Result

Promoted project.cpm and project.stn to preview with their alpha|beta|gamma class (new optional class key in algorithms.toml, read and checked by the registry test), published campion-project-scheduling and added it to the facade's default features, and recorded clean benchmark figures from commit eb5f629a on both pages.

Validation:

- just rust passed; zdev check scheduling --format json returned ok; clean manifest runs gave dirty false, no contradiction, optimal costs.
