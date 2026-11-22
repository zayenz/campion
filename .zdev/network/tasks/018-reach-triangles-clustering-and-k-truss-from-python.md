+++
schema_version = 1
id = "network-018"
key = "graph-measures-python"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-016"]
+++
# Reach triangles, clustering and k-truss from Python

## Outcome

The preview triangle, clustering and k-truss measures are available from `campion.graph`, marked preview, with the same results as Rust.

## Context

Follow the existing `campion.graph` binding in `bindings/python/src/graph.rs` and `bindings/python/campion/graph.py`, and keep the `.pyi` stubs in step. Bindings expose preview and stable algorithms only ("What bindings expose" in `docs/architecture.md`), so the building blocks from `simple-view` stay out. Exact rationals must stay exact across the boundary; say how in the stubs.

## Done when

- [x] Each measure has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] Rational results arrive exactly, and a multigraph fixture gives the documented simple-graph result.
- [x] The pages gain Python sections.

## Validation

- Run `just check`.

## Result

campion.graph exposes the preview triangle_counts, clustering and truss_decomposition measures; Clustering ratios cross exactly as fractions.Fraction, the .pyi stubs say so, pytests and CLI tests assert the same results on the committed fixtures including the multigraph fixture, and the triangles and k-truss pages gained Python sections.

Validation:

- just check passed: Rust fmt, clippy, tests and docs, 672 Python tests, ruff and ty, 10/10 C++ ctest
- Independent verification against snapshot W8af6e78e756f39d4 passed; documented Python examples printed the documented output
