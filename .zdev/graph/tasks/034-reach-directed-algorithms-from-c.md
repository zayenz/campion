+++
schema_version = 1
id = "graph-034"
key = "cpp-directed"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-026", "graph-030"]
+++
# Reach directed algorithms from C++

## Outcome

SCC and arborescence are available from `campion/graph` with the same results as Rust.

## Context

Follow `cpp-graph`. Workspaces are opaque handles, so callers can reuse them. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
