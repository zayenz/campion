+++
schema_version = 1
id = "graph-030"
key = "cpp-flows"
area = "graph"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] `Digraph` is exposed.

## Validation

- Run `just check`.

## Result

campion::graph exposes Digraph, Dinic maximum flow with reusable workspaces, the Stoer-Wagner global minimum cut and the Gusfield cut tree, with the same results as the CLI on shared fixtures; the generated headers are committed.

Validation:

- just cpp passed
- just check passed, including ffi-check
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review, one correction pass, a passing focused recheck
