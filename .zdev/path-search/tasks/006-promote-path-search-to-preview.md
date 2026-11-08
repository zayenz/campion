+++
schema_version = 1
id = "path-search-006"
key = "promote-paths"
area = "path-search"
status = "done"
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

- [x] A clean run of every path manifest gives lines with `dirty` false and no contradiction.
- [x] Each solver has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `campion-path-search` is enabled in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and the documentation pages state the measured figures.

## Validation

- Run `just rust`.
- Run `zdev check path-search`.

## Result

Promoted the six path solvers to preview, with registry entries, registry module checks, path-search as a facade default, publish = false removed, and measured results from clean runs at e1adbaf on every page.

Validation:

- six path manifests run from the clean tree at e1adbaf: 18 lines, dirty false, no contradiction (output in target/, not committed)
- cargo bench -p campion-path-search run from the clean tree
- just rust passed
- just check passed
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review passed
