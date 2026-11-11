+++
schema_version = 1
id = "graph-063"
key = "cpp-flow-extensions"
area = "graph"
status = "open"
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

- [ ] Each exposed solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
