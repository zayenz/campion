+++
schema_version = 1
id = "graph-048"
key = "python-orders"
area = "graph"
status = "done"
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

- [x] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

campion.graph exposes core_decomposition, greedy_colouring (dsatur, largest_first, smallest_last, rlf), recognise_chordal and tree_decomposition (min_fill, min_degree) with read-only int64 certificate arrays, typed stubs, Iris-fixture pytests and documented Python examples.

Validation:

- just check exited 0 (fmt, clippy -D warnings, workspace tests, rustdoc, maturin develop, ruff, ty, pytest 609 passed, C++/ffi checks)
- Independent verification passed against snapshot Waee9ff37c9d077c4; pytest expectations agree with crates/campion-cli/tests/graph.rs and documented Python examples print the documented output
