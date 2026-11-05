+++
schema_version = 1
id = "graph-030"
key = "cpp-flows"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-017", "graph-028"]
+++
# Reach flows and cuts from C++

## Outcome

Max flow, global cut and the cut tree are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-graph`. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] `Digraph` is exposed.

## Validation

- Run `just check`.
