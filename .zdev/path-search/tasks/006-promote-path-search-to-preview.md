+++
schema_version = 1
id = "path-search-006"
key = "promote-paths"
area = "path-search"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["path-search-001", "path-search-002", "path-search-003", "path-search-004", "path-search-005", "graph-009"]
+++
# Promote path search to preview

## Outcome

Every path algorithm is a preview algorithm: its results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-009` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of every path manifest gives lines with `dirty` false and no contradiction.
- [ ] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] `campion-path-search` is enabled in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check path-search`.
