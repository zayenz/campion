+++
schema_version = 1
id = "graph-023"
key = "promote-matching"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-012", "graph-013", "graph-018", "graph-022", "graph-009", "graph-036"]
+++
# Promote matching to preview

## Outcome

Hopcroft-Karp, assignment, Edmonds and the weighted blossom are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-009` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [ ] A clean run of the matching and assignment manifests gives lines with `dirty` false and no contradiction.
- [ ] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [ ] The documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check graph`.
