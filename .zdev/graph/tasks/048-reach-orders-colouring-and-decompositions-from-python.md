+++
schema_version = 1
id = "graph-048"
key = "python-orders"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-047"]
+++
# Reach orders, colouring and decompositions from Python

## Outcome

Degeneracy, the greedy colourings, chordal recognition and the min-fill and min-degree tree decompositions are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose core numbers and the degeneracy order; the four colourings with the clique bound; the chordal verdict with its order or cycle, and the chordal clique, colouring and independent set; and the tree decompositions as bags, tree edges and width. Certificates come back as arrays, and the `.pyi` stubs stay in step with the extension. Building blocks stay Rust-only unless named here.

## Done when

- [ ] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.
