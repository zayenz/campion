+++
schema_version = 1
id = "clique-010"
key = "python"
area = "clique"
status = "done"
complexity = "standard"
afk = true
blocked_by = ["clique-009"]
+++
# Reach the clique solvers from Python

## Outcome

Every preview solver in campion-clique is available from `campion.clique` on `campion.graph` graphs, with the same results and statuses as Rust.

## Context

Follow `campion.path_search` (path-search-007): one extension shares the graph objects between modules (ADR 0003), so `campion.graph` graphs pass straight in. Keep the `.pyi` stubs in step with the extension.

## Boundaries

- Proof logging is not exposed here.

## Done when

- [x] Each solver has a pytest on a committed fixture, including a node limit giving `Feasible`, and a CLI test asserts the same expected result.
- [x] The stubs type the new module.

## Validation

- Run `just check`.

## Result

Exposed every preview clique solver from campion.clique on campion.graph graphs, with typed stubs, pytest coverage on committed DIMACS fixtures read through the Iris edge spec (including node-limit Feasible cases), and matching CLI tests.

Validation:

- just check exited 0 (Rust tests, ruff, ty, 573 pytest tests, 7 CTest tests, clang-format, clang-tidy, consumer build)
- Independent verification passed against snapshot W08f6556bc5b212ac
