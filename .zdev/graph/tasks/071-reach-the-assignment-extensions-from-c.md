+++
schema_version = 1
id = "graph-071"
key = "cpp-assignment"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-069"]
+++
# Reach the assignment extensions from C++

## Outcome

The assignment workspace with re-solving and forced-pair costs, bottleneck assignment and k-best assignment are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-directed` (`graph-034`): the Diplomat bridge in `bindings/cpp/src/graph.rs`, ctests in `bindings/cpp/tests/`. Expose the assignment workspace with its re-solve after cost changes and forbidden pairs and its forced-pair costs, since C++ callers embed it in loops; bottleneck assignment with its certificate; and k-best assignments. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the generated headers with the bridge.

## Done when

- [ ] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
