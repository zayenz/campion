+++
schema_version = 1
id = "graph-062"
key = "python-flow-extensions"
area = "graph"
status = "done"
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

- [x] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

Python reaches push-relabel (highest-label and FIFO) through maximum_flow's algorithm choice, Hao-Orlin through global_minimum_cut on a Graph or Digraph, and feasible circulation with lower bounds returning a flow or a HoffmanBarrier, with matching stubs, docs examples and fixture-backed pytests.

Validation:

- just check passed (Rust stages rerun separately after a time limit; python 784 tests; cpp ctest 13/13)
- Docs Python examples print the documented output
- pytest and CLI tests agree on the shared Iris-read fixtures
