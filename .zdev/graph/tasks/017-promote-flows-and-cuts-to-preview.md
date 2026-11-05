+++
schema_version = 1
id = "graph-017"
key = "promote-flows"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-016", "graph-009"]
+++
# Promote flows and cuts to preview

## Outcome

Dinic, Stoer-Wagner and the cut tree are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-009` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the three flow and cut manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Dinic, Stoer-Wagner and the cut tree are preview algorithms: a clean run at 5207f0d gave nine lines with dirty false and no contradiction, algorithms.toml lists them, the registry test checks their modules, and the pages state the figures. Connectivity stays a library building block with no registry entry.

Validation:

- Clean run of the three manifests at 5207f0d: nine lines, dirty false, no contradiction
- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed; every page figure matches the records
