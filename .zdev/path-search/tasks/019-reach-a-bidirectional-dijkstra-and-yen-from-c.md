+++
schema_version = 1
id = "path-search-019"
key = "cpp-point-to-point"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["path-search-015"]
+++
# Reach A*, bidirectional Dijkstra and Yen from C++

## Outcome

A*, bidirectional Dijkstra and Yen's algorithm are available from `campion/path_search` with the same results as Rust.

## Context

Extend the bridge in `bindings/cpp/src/path_search.rs` and `bindings/cpp/tests/path_search.cpp`. The A* heuristic is one estimate per node for the given target, as in Python. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A* takes a per-node heuristic and gives Dijkstra's distance with a consistent one, an inconsistent one is reported as an error, and the generated headers are committed.

## Validation

- Run `just check`.
