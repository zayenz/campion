+++
schema_version = 1
id = "path-search-017"
key = "cpp-cycles"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["path-search-014"]
+++
# Reach the cycle solvers from C++

## Outcome

The minimum mean and minimum ratio cycle solvers are available from `campion/path_search`, on the same opaque graphs, with the same results as Rust.

## Context

Extend the bridge in `bindings/cpp/src/path_search.rs` and `bindings/cpp/tests/path_search.cpp`. Run `just ffi-generate` and commit the headers.

## Done when

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] An acyclic digraph gives the infeasible outcome, and the generated headers are committed.

## Validation

- Run `just check`.

## Result

The minimum mean and minimum ratio cycle solvers are reachable from campion/path_search on the opaque graphs, returning outcomes with status, cycle and potentials that match Rust; ctests cover committed fixtures and the acyclic infeasible case, and the generated headers are committed.

Validation:

- just check passed (rust, python, cpp)
