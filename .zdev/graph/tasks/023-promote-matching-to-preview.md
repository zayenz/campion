+++
schema_version = 1
id = "graph-023"
key = "promote-matching"
area = "graph"
status = "done"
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

- [x] A clean run of the matching and assignment manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Hopcroft-Karp, assignment, Edmonds and the weighted blossom are preview algorithms with measured figures. The weighted blossom was measured at 489592a on its rewritten core; the other three at 419db77, and nothing they measure changed since.

Validation:

- just rust\njust check\njust msrv\nzdev check graph --format json\ngit diff --check
