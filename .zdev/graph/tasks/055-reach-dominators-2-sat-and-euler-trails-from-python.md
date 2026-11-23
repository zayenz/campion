+++
schema_version = 1
id = "graph-055"
key = "python-directed-classics"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-054"]
+++
# Reach dominators, 2-SAT and Euler trails from Python

## Outcome

Dominators, 2-SAT and Euler trails are available from `campion.graph` with the same results as Rust.

## Context

Follow `python-directed` (`graph-033`): `bindings/python/src/graph.rs`, `bindings/python/campion/graph.py` and its stubs, tests in `bindings/python/tests/test_graph.py`. Expose immediate dominators with the low-high order; 2-SAT taking clauses as arrays of signed literals, returning an assignment or the implication cycle; and Euler trails on `Graph` and `Digraph` with their obstruction. Certificates come back as arrays, and the `.pyi` stubs stay in step with the extension. Building blocks stay Rust-only unless named here.

## Done when

- [x] Each exposed solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.

## Validation

- Run `just check`.

## Result

campion.graph exposes dominator_tree, two_sat and euler_trail with read-only NumPy certificates and obstructions; pytests on committed fixtures match the CLI tests.

Validation:

- just check passed: Rust fmt, clippy, tests and docs; Python ruff, ty and pytest (708 passed); C++ build, ctest 11/11 and clang tooling
- Independent verification passed on snapshot Wd415497fc7698738
