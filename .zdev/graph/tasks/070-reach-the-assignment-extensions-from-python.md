+++
schema_version = 1
id = "graph-070"
key = "python-assignment"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-069"]
+++
# Reach the assignment extensions from Python

## Outcome

Forced-pair costs, bottleneck assignment and k-best assignment are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose forced-pair costs as a matrix for dense input and a cost per edge for sparse input; bottleneck assignment with its certificate; and k-best assignments as a list of assignments with their costs. Certificates come back as arrays, and the `.pyi` stubs stay in step with the extension. Building blocks stay Rust-only unless named here.

## Done when

- [ ] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
