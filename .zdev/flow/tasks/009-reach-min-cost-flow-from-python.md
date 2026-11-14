+++
schema_version = 1
id = "flow-009"
key = "python"
area = "flow"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["flow-007", "flow-004"]
+++
# Reach min-cost flow from Python

## Outcome

Every preview algorithm in `campion-flow`, and the builders, are available from `campion.flow`, on `campion.graph` digraphs, with the same results as Rust.

## Context

Follow the `campion.path_search` binding: `bindings/python/src/path_search.rs`, `bindings/python/campion/path_search.py` and its stub in `bindings/python/campion/_campion/`. One extension shares `Digraph` between modules (ADR 0003), so graph objects pass directly: a `Digraph` for min-cost flow, and a `Graph` or a `Digraph` for the Chinese postman. Expose the SSP workspace, so that repeated solves reuse it and can warm-start. Keep the stubs in step.

## Done when

- [x] Each solver and builder has a pytest on a committed `p min`, `p edge` or `p sp` fixture or a small built instance, and a CLI test asserts the same expected result for each solver.
- [x] A `campion.graph.Digraph` passes straight into `campion.flow`, and the Chinese postman accepts both an undirected `campion.graph.Graph` and a `Digraph`.
- [x] One SSP workspace reused for two solves, the second warm-started after a cost change, gives the same results as two cold solves.
- [x] Infeasible outcomes come back with their cut, and unbounded outcomes with their base flow and cycle.

## Validation

- Run `just check`.

## Result

campion.flow exposes SSP, network simplex, the Chinese postman, and the transportation, b-matching and semi-assignment builders on campion.graph graphs, with a reusable warm-startable SSP workspace, typed infeasible-cut and unbounded-cycle outcomes, typed stubs, pytest coverage and Python examples on the flow documentation pages.

Validation:

- just check passed: Rust fmt, Clippy -D warnings, tests and docs; Python maturin develop, ruff, ty and pytest (554 passed); C++ diplomat header diff, CMake build and ctest (6 of 6)
- Python examples in docs/algorithms/flow-ssp.md, flow-network-simplex.md and flow-chinese-postman.md print the documented output
- Independent verification against snapshot W8a5c22cffc2835fa passed all four done-when criteria
