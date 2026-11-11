+++
schema_version = 1
id = "flow-010"
key = "cpp"
area = "flow"
status = "open"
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

- [ ] Each solver and builder has a ctest on a committed fixture or a small built instance, and a CLI test asserts the same expected result for each solver.
- [ ] The Chinese postman solves both an undirected graph and a digraph through their handles.
- [ ] One SSP workspace handle solves several networks in turn, warm-starting from the previous potentials, and the generated headers are committed.

## Validation

- Run `just check`.
