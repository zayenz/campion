+++
schema_version = 1
id = "graph-077"
key = "python-g12"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-076"]
+++
# Reach planarity, maximal cliques and edge colouring from Python

## Outcome

Planarity testing (embedding or Kuratowski witness), maximal clique enumeration and edge colouring are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose the planarity verdict with the embedding's rotation system or the Kuratowski edge set, maximal cliques as a list (with an optional limit), and the edge colouring as a colour per edge. The `.pyi` stubs stay in step with the extension.

## Done when

- [ ] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
