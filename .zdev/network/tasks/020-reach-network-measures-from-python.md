+++
schema_version = 1
id = "network-020"
key = "network-python"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-017", "network-023", "network-024"]
+++
# Reach network measures from Python

## Outcome

Every preview algorithm in `campion-network` is available from `campion.network`, on `campion.graph` graphs, with the same results as Rust.

## Context

Follow `path-search-007`: one extension shares `Graph` and `Digraph` between modules (ADR 0003), so graphs pass directly. Add `bindings/python/src/network.rs` and `bindings/python/campion/network.py`, and keep the `.pyi` stubs in step. Exact rationals, the betweenness overflow error, residuals and the explicit policies must all be visible in Python.

## Done when

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A `campion.graph.Graph` and a `campion.graph.Digraph` pass straight into `campion.network`.
- [ ] The betweenness overflow error and an unconverged PageRank are distinct, typed outcomes.
- [ ] The pages gain Python sections.

## Validation

- Run `just check`.
