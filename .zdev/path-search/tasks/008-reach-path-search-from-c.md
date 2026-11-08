+++
schema_version = 1
id = "path-search-008"
key = "cpp"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-006", "graph-030"]
+++
# Reach path search from C++

## Outcome

Every preview algorithm in `campion-path-search` is available from `campion/path_search`, on the same opaque graphs, with the same results as Rust.

## Context

Follow the `campion/graph` bridge. Workspaces and the hierarchy are opaque handles. Run `just ffi-generate` and commit the headers.

## Done when

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A hierarchy is built once and queried many times through its handle, and the generated headers are committed.

## Validation

- Run `just check`.

## Result

Added the campion/path_search Diplomat bridge: Dijkstra workspaces, Bellman-Ford, DAG shortest and longest paths, Floyd-Warshall and Johnson, and a contraction hierarchy queried through separate workspace handles. Includes status-enum outcomes, error results, generated headers, ctests on committed fixtures, allocation tests and C++ sections on the pages.

Validation:

- just rust passed
- just check passed (cpp 6/6 ctests, ffi-check matches, 484 pytest)
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review passed
