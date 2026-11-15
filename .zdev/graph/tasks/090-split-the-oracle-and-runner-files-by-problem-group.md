+++
schema_version = 1
id = "graph-090"
key = "split-oracle-runner"
area = "graph"
status = "done"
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

- [x] Both are module directories split by problem group, and every public item keeps its path.
- [x] `just rust` passes with no test changed.

## Validation

- Run `just rust`.

## Result

Split campion-graph's brute_force.rs and runner.rs into brute_force/ and runner/ directories with one module per problem group, re-exported so every public path is unchanged.

Validation:

- just rust passed
- Independent verification confirmed a pure move: no code lines added, removed or changed apart from use/mod declarations, module headings and one rustdoc link path
