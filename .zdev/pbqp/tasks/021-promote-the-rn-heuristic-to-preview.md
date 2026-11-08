+++
schema_version = 1
id = "pbqp-021"
key = "promote-heuristic"
area = "pbqp"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
slice = "core"
blocked_by = ["pbqp-020"]
+++
# Promote the RN heuristic to preview

## Outcome

The three named heuristic configurations are registered at preview, and their quality against `pbqp.rn_llvm` is recorded.

## Context

Follow the precedent: `path-search-006` (`.zdev/path-search/tasks/006-promote-path-search-to-preview.md`) and the Maturity and Benchmarking sections of `docs/architecture.md`. ADR 0009 needs one manifest per solver id. Run each manifest from a clean checkout, writing results to `target/`; results are evidence and are not committed, and the documentation page states the figures and their commit. If a gate is not met, fix the gap or report it rather than lowering the gate. For a heuristic, ADR 0006's cross-check gate means: every result passes the checker, and on instances within the brute-force limit no reported cost is below the brute-force optimum and every `Optimal` result equals it. Quality is the per-instance cost gap to `pbqp.rn_llvm` and the count of wins, ties and losses.

## Boundaries

- Do not commit benchmark result files.

## Done when

- [ ] A clean run of each heuristic manifest gives lines with `dirty` false and no contradiction.
- [ ] Each id has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and a `docs/algorithms/` page states the measured figures, including each configuration's cost gap and win/tie/loss counts against `pbqp.rn_llvm`.

## Validation

- Run `just check`.
- Run `zdev check pbqp`.
