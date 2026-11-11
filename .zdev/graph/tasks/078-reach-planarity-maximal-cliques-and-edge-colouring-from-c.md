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
# Reach planarity, maximal cliques and edge colouring from C++

## Outcome

Planarity testing (embedding or Kuratowski witness), maximal clique enumeration and edge colouring are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose the planarity verdict with the embedding or the Kuratowski edge set, maximal cliques, and the edge colouring. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [ ] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
