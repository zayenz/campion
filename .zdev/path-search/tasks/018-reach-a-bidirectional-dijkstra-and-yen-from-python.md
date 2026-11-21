+++
schema_version = 1
id = "path-search-018"
key = "python-point-to-point"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["path-search-015"]
+++
# Reach A*, bidirectional Dijkstra and Yen from Python

## Outcome

A*, bidirectional Dijkstra and Yen's algorithm are available from `campion.path_search` with the same results as Rust.

## Context

Extend the existing binding in `bindings/python/src/path_search.rs`, `bindings/python/campion/path_search.py` and `bindings/python/tests/test_path_search.py`. A heuristic callback costs more than it gives, so the binding takes the A* heuristic as one estimate per node for the given target, and an inconsistent one raises the typed error as a Python exception. Keep the stubs in step.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A* takes a per-node heuristic and gives Dijkstra's distance with a consistent one, and an inconsistent one raises an exception.

## Validation

- Run `just check`.

## Result

Expose astar, bidirectional_dijkstra and yen (with SimplePath) from campion.path_search with matching .pyi stubs, fixture-based tests and Python examples in the three algorithm pages

Validation:

- just check exited 0
- pytest bindings/python/tests/test_path_search.py: 178 passed
- Python examples in the astar, bidirectional and yen doc pages print the documented output
