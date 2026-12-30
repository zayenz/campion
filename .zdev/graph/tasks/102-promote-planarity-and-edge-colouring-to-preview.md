+++
schema_version = 1
id = "graph-102"
key = "promote-planarity-edge-colouring"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = ["graph-072", "graph-075"]
+++
# Promote planarity and edge colouring to preview

## Outcome

Planarity testing and edge colouring are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

The user unparked graph-072 and graph-075 on 2026-12-29 (graph-101), and graph-076 to graph-078 cover maximal cliques only. Do for these two what `graph-076` did for maximal cliques. Read "Benchmarking" and "Maturity" in `docs/architecture.md`. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the planarity and edge-colouring manifests gives lines with `dirty` false and no contradiction.
- [x] `graph.planarity` and `graph.edge_colouring` have preview entries in `algorithms.toml`, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] Each documentation page states the measured figures, their commit and the load they were measured under.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

graph.planarity and graph.edge_colouring are preview. Three clean runs of each manifest at 7b122014 gave no contradiction, and each page states the figures, their commit and the load.

Validation:

- Independent review PASS with no findings; every table cell recomputed from the raw records
- just rust exit 0, 4,680 tests
- NetworkX comparison of both manifests: 0 mismatches
