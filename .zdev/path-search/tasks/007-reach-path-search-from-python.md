+++
schema_version = 1
id = "path-search-007"
key = "python"
area = "path-search"
status = "done"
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

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A `campion.graph.Digraph` passes straight into `campion.path_search`.

## Validation

- Run `just check`.

## Result

Added campion.path_search with Dijkstra, Bellman-Ford, DAG shortest and longest paths, Floyd-Warshall, Johnson and a ContractionHierarchy class, all taking campion.graph graphs directly, with union outcome types, read-only arrays, stubs, fixture tests and Python sections on the pages.

Validation:

- just rust passed
- just check passed (484 pytest, ruff and ty clean)
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review passed
