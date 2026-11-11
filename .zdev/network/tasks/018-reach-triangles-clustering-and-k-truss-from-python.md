+++
schema_version = 1
id = "network-018"
key = "graph-measures-python"
area = "network"
status = "open"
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

- [ ] Each measure has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] Rational results arrive exactly, and a multigraph fixture gives the documented simple-graph result.
- [ ] The pages gain Python sections.

## Validation

- Run `just check`.
