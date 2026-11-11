+++
schema_version = 1
id = "graph-062"
key = "python-flow-extensions"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-061"]
+++
# Reach circulation, push-relabel and Hao-Orlin from Python

## Outcome

Feasible circulation, push-relabel and Hao-Orlin are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose feasible circulation with lower bounds and supplies, returning the flow or the barrier set; push-relabel as an algorithm choice on the existing maximum flow, with the FIFO mode; and the directed global minimum cut. Certificates come back as arrays, and the `.pyi` stubs stay in step with the extension. Building blocks stay Rust-only unless named here.

## Done when

- [ ] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
