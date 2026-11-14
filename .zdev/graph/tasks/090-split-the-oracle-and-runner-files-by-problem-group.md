+++
schema_version = 1
id = "graph-090"
key = "split-oracle-runner"
area = "graph"
status = "open"
complexity = "routine"
afk = true
priority = "high"
blocked_by = []
+++
# Split the oracle and runner files by problem group

## Outcome

`campion_graph::brute_force` and `campion_graph::runner` are directories with one file per problem group, with unchanged public paths.

## Context

`crates/campion-graph/src/brute_force.rs` is about 1,600 lines with 36 public functions across forests, matching, assignment, network measures and truss, and `src/runner.rs` is about 880 lines for 20 adapters with about twelve more planned. Every algorithm task edits both, so parallel agents conflict there. Run it alone, not in a parallel batch. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- A pure move: change no behaviour or signature.

## Done when

- [ ] Both are module directories split by problem group, and every public item keeps its path.
- [ ] `just rust` passes with no test changed.

## Validation

- Run `just rust`.
