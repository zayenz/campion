+++
schema_version = 1
id = "graph-103"
key = "python-planarity-edge-colouring"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-102"]
+++
# Reach planarity and edge colouring from Python

## Outcome

Planarity testing and edge colouring are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-g12` (`graph-077`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Planarity returns its embedding or its Kuratowski subdivision, and edge colouring returns a colour per edge, each as arrays. A non-bipartite graph with parallel edges raises the typed error that Rust returns. The `.pyi` stubs stay in step with the extension.

## Done when

- [ ] Each algorithm has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The pytests cover a planar graph, a non-planar graph and the refused multigraph.

## Validation

- Run `just check`.
