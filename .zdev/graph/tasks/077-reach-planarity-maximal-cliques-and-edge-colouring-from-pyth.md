+++
schema_version = 1
id = "graph-077"
key = "python-g12"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-076"]
+++
# Reach maximal clique enumeration from Python

## Outcome

Maximal clique enumeration is available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose maximal cliques as a list with an optional limit on how many to return; the limit uses the library's stop callback, so Python code never runs inside the enumeration. Planarity and edge colouring are parked (graph-072, graph-075) and get their own binding tasks when unparked. The `.pyi` stubs stay in step with the extension.

## Done when

- [x] Maximal clique enumeration has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

Python reaches maximal clique enumeration: campion.graph.maximal_cliques(graph, limit=None) enumerates in Rust with the GIL released, stops at the limit inside Rust, and returns read-only int64 arrays in the Rust callback order; k_best_assignments shares the new read_count helper.

Validation:

- just python (829 passed) and just rust passed on the integrated index; independent verifier pass
