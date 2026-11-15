+++
schema_version = 1
id = "path-search-015"
key = "promote-point-to-point"
area = "path-search"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = ["path-search-012", "path-search-013"]
+++
# Promote A*, bidirectional Dijkstra and Yen to preview

## Outcome

A*, bidirectional Dijkstra and Yen's algorithm are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Do as `promote-paths` and `promote-cycles` did: clean runs into `target/`, results not committed, and a gap fixed or reported rather than the gate lowered.

## Done when

- [x] A clean run of `benchmarks/path-search-astar.toml`, `benchmarks/path-search-bidirectional.toml` and `benchmarks/path-search-yen.toml` gives lines with `dirty` false and no contradiction.
- [x] `path-search.astar`, `path-search.bidirectional` and `path-search.yen` have preview entries in `algorithms.toml`, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check path-search`.

## Result

Promoted A*, bidirectional search and Yen's k-shortest paths to preview with measured benchmark figures from commit 69cbe109 recorded on each algorithm page

Validation:

- just rust
- zdev check path-search
- git diff --check
