+++
schema_version = 1
id = "graph-027"
key = "python-graph"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-009"]
+++
# Solve spanning forests from Python

## Outcome

`campion.graph` in Python builds a `Graph` from arrays and returns a minimum spanning forest, with the same result as Rust.

## Context

Follow `bindings/python/src/pbqp.rs` and `bindings/python/campion/pbqp.py`, and keep the `.pyi` stubs in step. Read section 8 of [representation.md](../background/representation.md). `Graph` is a `frozen` pyclass holding `Arc<Graph>`, arrays arrive through `pyo3::buffer`, the dtype picks `i64` or `f64`, and solves release the GIL. Preview algorithms are marked as preview, as PBQP's is. This sets the path for the other algorithms.

## Done when

- [ ] A pytest builds a graph from numpy arrays and from lists and gets the expected edges for both cost types.
- [ ] An out-of-range endpoint raises `ValueError`, and a weight array of the wrong length raises `ValueError`.
- [ ] The same committed fixture and expected result are asserted by a CLI test and by this binding's test.

## Validation

- Run `just check`.
