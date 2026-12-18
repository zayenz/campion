+++
schema_version = 1
id = "graph-070"
key = "python-assignment"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-069"]
+++
# Reach the assignment extensions from Python

## Outcome

Forced-pair costs, bottleneck assignment and k-best assignment are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. What to expose (decided 2026-12-12 after the external review): results on the existing `Graph` and `Sides` representations, not internal state. Forced-pair costs must distinguish a pair with no completion, which Rust reports as infinite cost, from a finite but very expensive pair; return `None` in Python or a separate flag in C++ rather than a large sentinel number. k-best assignments come back as a list of assignments with their costs; do not expose Murty's partition queue. Bottleneck assignment returns its certificate, the Hall set of nodes whose pairs strictly below the bottleneck cannot cover them. Expose forced-pair costs as one-shot functions: a matrix for dense input and a cost per edge for sparse input. Python callers solve once per call, so no workspace is needed. Certificates come back as arrays, and the `.pyi` stubs stay in step with the extension. Building blocks stay Rust-only unless named here.

## Boundaries

- Expose results and workspaces that Rust already has; do not add solver features.

## Done when

- [x] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A pytest shows a forced pair with no completion returning `None` and a finite expensive pair returning its cost.

## Validation

- Run `just check`.

## Result

Expose forced-pair costs (sparse and dense, None for no completion), bottleneck assignment with its Hall-set certificate, and k-best assignment from campion.graph, with stubs, pytests and docs.

Validation:

- just check exited 0; git diff --check and git diff --cached --check clean; independent verification passed against snapshot W49092ed0955ee211.
