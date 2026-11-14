+++
schema_version = 1
id = "path-search-016"
key = "python-cycles"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-014"]
+++
# Reach the cycle solvers from Python

## Outcome

The minimum mean and minimum ratio cycle solvers are available from `campion.path_search`, on `campion.graph` digraphs, with the same results as Rust.

## Context

Extend the existing binding in `bindings/python/src/path_search.rs`, `bindings/python/campion/path_search.py` and `bindings/python/tests/test_path_search.py`. Return the certificate (cycle and potentials) as well as the value. Keep the stubs in step.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] An acyclic digraph gives the infeasible outcome with its witness.

## Validation

- Run `just check`.

## Result

campion.path_search exposes min_mean_cycle and min_ratio_cycle on campion.graph digraphs with int64 weights (and times). They return MeanCycle or RatioCycle with an exact Fraction, the cycle, start node, edges and potentials, or a TopologicalOrder witness for acyclic input. Stubs, docs and a CLI certificate assertion are updated.

Validation:

- just check passed (Rust fmt, clippy, tests, docs; Python ruff, ty, pytest 523 passed; C++ ffi-check, ctest, clang-format, clang-tidy, archive test). Pytests on committed fixtures match the CLI tests.
