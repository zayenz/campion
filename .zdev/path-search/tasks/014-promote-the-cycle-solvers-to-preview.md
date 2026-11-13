+++
schema_version = 1
id = "path-search-014"
key = "promote-cycles"
area = "path-search"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = ["path-search-009", "path-search-010"]
+++
# Promote the cycle solvers to preview

## Outcome

The minimum mean and minimum ratio cycle solvers are preview algorithms: their results are recorded and `algorithms.toml` says so.

## Context

Do as `promote-paths` did. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of `benchmarks/path-search-min-mean-cycle.toml` and `benchmarks/path-search-min-ratio-cycle.toml` gives lines with `dirty` false and no contradiction.
- [x] `path-search.min_mean_cycle` and `path-search.min_ratio_cycle` have preview entries in `algorithms.toml`, their modules are checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation pages state the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check path-search`.

## Result

Promoted the minimum mean and minimum ratio cycle solvers to preview: clean benchmark runs give optimal lines with dirty false and no contradiction, algorithms.toml has preview entries, the registry test checks both modules, and the pages record figures, hardware, commit and reproduce command.

Validation:

- just rust passed
- zdev check path-search passed
- git diff --check clean
