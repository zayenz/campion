+++
schema_version = 1
id = "graph-078"
key = "cpp-g12"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-076"]
+++
# Reach maximal clique enumeration from C++

## Outcome

Maximal clique enumeration is available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose maximal cliques with an optional limit on how many to return. Planarity and edge colouring are parked (graph-072, graph-075) and get their own binding tasks when unparked. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [x] Maximal clique enumeration has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

Added campion::graph::maximal_cliques to the C++ bridge with an optional limit, an opaque MaximalCliques result (count, nodes, offsets) and a Panic-only CliqueError; ctest over committed fixtures agrees with the CLI and Python results; regenerated headers; C++ example in docs/algorithms/graph-maximal-cliques.md.

Validation:

- Worktree verifier: just cpp exit 0 (ffi-check clean, ctest 16/16), just rust exit 0; doc example compiled and run; identical staged diff on main.
