+++
schema_version = 1
id = "graph-076"
key = "promote-g12"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = ["graph-072", "graph-073", "graph-075"]
+++
# Promote planarity, maximal cliques and edge colouring to preview

## Outcome

Planarity testing, maximal clique enumeration and edge colouring are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of the planarity, maximal-clique and edge-colouring manifests gives lines with `dirty` false and no contradiction.
- [ ] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check graph`.
