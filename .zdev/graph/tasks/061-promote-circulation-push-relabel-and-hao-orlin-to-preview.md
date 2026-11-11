+++
schema_version = 1
id = "graph-061"
key = "promote-flow-extensions"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-057", "graph-059", "graph-060"]
+++
# Promote circulation, push-relabel and Hao-Orlin to preview

## Outcome

Feasible circulation, push-relabel and Hao-Orlin are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of the circulation, push-relabel and Hao-Orlin manifests gives lines with `dirty` false and no contradiction.
- [ ] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check graph`.
