+++
schema_version = 1
id = "graph-029"
key = "python-flows"
area = "graph"
status = "open"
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

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] `Digraph` is exposed.

## Validation

- Run `just check`.
