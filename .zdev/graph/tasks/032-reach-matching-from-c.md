+++
schema_version = 1
id = "graph-032"
key = "cpp-matching"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-023", "graph-028"]
+++
# Reach matching from C++

## Outcome

Bipartite, assignment, general and weighted matching are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-graph`. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A workspace is reused across calls in a test.

## Validation

- Run `just check`.
