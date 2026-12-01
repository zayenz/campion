+++
schema_version = 1
id = "graph-063"
key = "cpp-flow-extensions"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-061"]
+++
# Reach circulation, push-relabel and Hao-Orlin from C++

## Outcome

Feasible circulation, push-relabel and Hao-Orlin are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose feasible circulation with lower bounds and supplies, returning the flow or the barrier set; push-relabel as an algorithm choice on the existing maximum flow, with the FIFO mode and its workspace; and the directed global minimum cut. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [x] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

C++ bindings reach feasible circulation, push-relabel (both modes) and Hao-Orlin, with ctests on committed fixtures matching the CLI results and C++ sections in the algorithm docs.

Validation:

- just check exited 0 (Rust fmt, clippy, tests, docs; Python build, ruff, ty, pytest; C++ ffi-check, cmake build, ctest 13/13, clang-format, clang-tidy, archive test)
- git diff --check clean
- independent verification against snapshot Wdf517a9dacb38888 passed
