+++
schema_version = 1
id = "path-search-016"
key = "python-cycles"
area = "path-search"
status = "open"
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

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] An acyclic digraph gives the infeasible outcome with its witness.

## Validation

- Run `just check`.
