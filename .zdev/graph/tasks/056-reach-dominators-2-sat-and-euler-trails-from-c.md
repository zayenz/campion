+++
schema_version = 1
id = "graph-056"
key = "cpp-directed-classics"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-054"]
+++
# Reach dominators, 2-SAT and Euler trails from C++

## Outcome

Dominators, 2-SAT and Euler trails are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose immediate dominators with the low-high order; 2-SAT taking clauses as arrays of signed literals, returning an assignment or the implication cycle; and Euler trails on `Graph` and `Digraph` with their obstruction. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [x] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

Added a C++ bridge for dominator trees, 2-SAT (with DIMACS CNF reading through Iris) and Euler trails in bindings/cpp/src/graph/classics.rs, generated headers, a classics ctest on committed fixtures, and C++ sections in the dominators, Euler and 2-SAT algorithm pages.

Validation:

- just check exited 0 (Rust fmt, clippy, tests, docs, Python checks, ffi-check against diplomat-tool 0.17.0, ctests including campion_classics, clang-format, clang-tidy, archive consumer test); independent verification passed.
