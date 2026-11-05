+++
schema_version = 1
id = "graph-009"
key = "promote-spanning"
area = "graph"
status = "done"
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

- [x] Results for the three spanning-forest manifests are recorded, each line clean and with no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures.
- [x] `campion-graph` is enabled in the facade's default features.
- [x] `publish = false` is gone from `crates/campion-graph/Cargo.toml`.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Kruskal, Filter-Kruskal and Prim are preview algorithms: their results are recorded at 92d57649, algorithms.toml lists them, the pages state the figures, campion-graph is a default facade feature and may be published.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier confirmed all five done-when items, nine clean records, page figures and citations, and facade tests with no defaults, graph only and pbqp only
- Its one finding, that the regeneration commands overwrite recorded files, was overturned on inspection: the pages follow the procedure docs/architecture.md prescribes and the committed PBQP page; the rule stops later commits rewriting a record, not a deliberate regeneration
