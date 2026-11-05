+++
schema_version = 1
id = "path-search-007"
key = "python"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-006", "graph-029"]
+++
# Reach path search from Python

## Outcome

Every preview algorithm in `campion-path-search` is available from `campion.path_search`, on `campion.graph` graphs, with the same results as Rust.

## Context

Follow the `campion.graph` binding. One extension shares `Graph` and `Digraph` between modules (ADR 0003), so the graph objects are passed directly. Keep the stubs in step.

## Done when

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A `campion.graph.Digraph` passes straight into `campion.path_search`.

## Validation

- Run `just check`.
