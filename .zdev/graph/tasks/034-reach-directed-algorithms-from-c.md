+++
schema_version = 1
id = "graph-034"
key = "cpp-directed"
area = "graph"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

campion::graph exposes strongly connected components through a reusable workspace, the condensation, and minimum arborescence for int64_t and double weights, with the same results as the CLI on shared fixtures; the generated headers are committed.

Validation:

- just rust passed
- just cpp passed
- just check passed, including ffi-check
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review passed
