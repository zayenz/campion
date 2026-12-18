+++
schema_version = 1
id = "graph-076"
key = "promote-g12"
area = "graph"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = ["graph-073"]
+++
# Promote maximal clique enumeration to preview

## Outcome

Maximal clique enumeration is a preview algorithm: its results are recorded and `algorithms.toml` says so.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). After the external review of 2026-12-12 this task covers maximal cliques only, so that they reach preview without waiting for planarity (graph-072) and edge colouring (graph-075), which are parked; those get their own promotion and binding tasks when they are unparked. Read "Benchmarking" and "Maturity" in `docs/architecture.md`, and see how `graph-026` did this. Run each manifest from a clean checkout, writing the output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it, rather than lowering the gate.

## Done when

- [x] A clean run of the maximal-clique manifest gives lines with `dirty` false and no contradiction.
- [x] `graph.maximal_cliques` has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] The documentation page states the measured figures and their commit.

## Validation

- Run `just rust`.
- Run `zdev check graph`.

## Result

Promoted graph.maximal_cliques to preview: recorded a clean benchmark run at f39b05c (five instances, all optimal and matching known counts), updated algorithms.toml, and documented the run with commit, machine, method and reproduction steps.

Validation:

- just rust exited 0
- zdev check graph exited 0
- git diff --check --cached clean
- Independent verification passed against snapshot W8b872ef1ee19e0fb
