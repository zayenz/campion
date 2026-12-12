+++
schema_version = 1
id = "graph-078"
key = "cpp-g12"
area = "graph"
status = "open"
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

- [ ] Maximal clique enumeration has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
