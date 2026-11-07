+++
schema_version = 1
id = "graph-032"
key = "cpp-matching"
area = "graph"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A workspace is reused across calls in a test.

## Validation

- Run `just check`.

## Result

campion::graph exposes Hopcroft-Karp, Edmonds and the weighted blossom through reusable workspaces, and assignment and minimum weight perfect matching as free functions, with the same results as the CLI on shared fixtures; the generated headers are committed.

Validation:

- just rust passed
- just cpp passed
- just check passed, including ffi-check
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review, one correction pass, a passing focused recheck
