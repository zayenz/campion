+++
schema_version = 1
id = "graph-047"
key = "promote-orders"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = ["graph-041", "graph-042", "graph-043", "graph-044"]
+++
# Promote orders, colouring and decompositions to preview

## Outcome

Degeneracy, DSATUR colouring, chordal recognition and the min-fill and min-degree tree decompositions are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the degeneracy, DSATUR, chordal, min-fill and min-degree manifests gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Promoted degeneracy, DSATUR, chordal recognition and min-fill/min-degree tree decompositions to preview: registry entries in algorithms.toml, registry test coverage, measured results with commit and reproduce commands on each page, and README listing.

Validation:

- just rust (fmt, clippy -D warnings, registry and graph tests); cargo test --workspace --locked and cargo doc -D warnings passed
- All five benchmark manifests run clean from HEAD 27c45e97: dirty false, no contradiction, status optimal, figures match pages
- zdev check graph and git diff --check clean
