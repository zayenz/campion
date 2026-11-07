+++
schema_version = 1
id = "graph-026"
key = "promote-directed"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["graph-024", "graph-025", "graph-009"]
+++
# Promote directed algorithms to preview

## Outcome

Strongly connected components and minimum arborescence are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-009` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the SCC and arborescence manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Strongly connected components and minimum arborescence are preview algorithms, with figures measured at ebd987a on a clean checkout.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- both manifests ran clean at ebd987a with dirty false and no contradiction
