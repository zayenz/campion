+++
schema_version = 1
id = "graph-029"
key = "python-flows"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-017", "graph-027"]
+++
# Reach flows and cuts from Python

## Outcome

Max flow, global cut and the cut tree are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-graph`. Certificates come back as arrays, and stubs stay in step.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] `Digraph` is exposed.

## Validation

- Run `just check`.

## Result

campion.graph exposes Digraph, Dinic maximum flow, Stoer-Wagner global minimum cut and the Gusfield cut tree, with certificates as arrays and the same results as the CLI on shared fixtures.

Validation:

- just rust passed
- just python passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- independent verification: full review passed
