+++
schema_version = 1
id = "graph-033"
key = "python-directed"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-026", "graph-029"]
+++
# Reach directed algorithms from Python

## Outcome

SCC and arborescence are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-graph`. Certificates come back as arrays, and stubs stay in step.

## Done when

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
