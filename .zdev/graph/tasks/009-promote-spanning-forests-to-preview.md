+++
schema_version = 1
id = "graph-009"
key = "promote-spanning"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-008"]
+++
# Promote spanning forests to preview

## Outcome

Kruskal, Filter-Kruskal and Prim are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `structure-007` did this. Run each manifest from a clean checkout, write the output outside the repository, and move it to `benchmarks/results/` afterwards, so that each line names a commit with `dirty` false. Results files are not rewritten later. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] Results for the three spanning-forest manifests are recorded, each line clean and with no contradiction.
- [ ] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] The documentation pages state the measured figures.
- [ ] `campion-graph` is enabled in the facade's default features.
- [ ] `publish = false` is gone from `crates/campion-graph/Cargo.toml`.

## Validation

- Run `just rust`.
- Run `zdev check graph`.
