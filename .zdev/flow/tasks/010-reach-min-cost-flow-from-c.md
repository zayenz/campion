+++
schema_version = 1
id = "flow-010"
key = "cpp"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-007", "flow-004"]
+++
# Reach min-cost flow from C++

## Outcome

Every preview algorithm in `campion-flow`, and the builders, are available from `campion/flow`, on the same opaque graphs, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp/src/path_search.rs` and its tests in `bindings/cpp/tests/`. The SSP workspace is an opaque handle. The Chinese postman takes an undirected graph or a digraph handle. Run `just ffi-generate` and commit the headers.

## Done when

- [x] Each solver and builder has a ctest on a committed fixture or a small built instance, and a CLI test asserts the same expected result for each solver.
- [x] The Chinese postman solves both an undirected graph and a digraph through their handles.
- [x] One SSP workspace handle solves several networks in turn, warm-starting from the previous potentials, and the generated headers are committed.

## Validation

- Run `just check`.

## Result

Exposed min-cost flow solvers (ssp int64/double, network simplex, transportation, b-matching, semi-assignment, Chinese postman for Graph and Digraph) and an Int64 SSP warm-start workspace through the Diplomat C++ bridge under campion/flow, with generated headers, a ctest mirroring the CLI fixtures, and updated algorithm docs.

Validation:

- just check passed: rustfmt, clippy -D warnings, workspace tests, rustdoc, Python checks, ffi-check, CMake build, 7 ctests including campion_min_cost_flow, clang-format, clang-tidy, archive consumer test
- Independent verification pass against snapshot W907fe45a4b9ae50e
