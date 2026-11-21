+++
schema_version = 1
id = "path-search-019"
key = "cpp-point-to-point"
area = "path-search"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A* takes a per-node heuristic and gives Dijkstra's distance with a consistent one, an inconsistent one is reported as an error, and the generated headers are committed.

## Validation

- Run `just check`.

## Result

The C++ bridge exposes A* and bidirectional Dijkstra workspaces and Yen's k shortest simple paths for Digraph and Graph, with PathError covering every Rust error, regenerated headers, ctest coverage against the CLI fixtures, and C++ sections on the algorithm pages.

Validation:

- just check passed (Rust, Python, C++, ffi-check, clang-format, clang-tidy, ctest, archive consumer)
- Independent verification passed against snapshot W4c20ec89d66a59b9 with no findings
