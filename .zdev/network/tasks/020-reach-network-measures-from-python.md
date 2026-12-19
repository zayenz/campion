+++
schema_version = 1
id = "network-020"
key = "network-python"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["network-017", "network-023", "network-024", "network-026"]
+++
# Reach network measures from Python

## Outcome

Every preview algorithm in `campion-network` is available from `campion.network`, on `campion.graph` graphs, with the same results as Rust, delivered in two passes: distance measures and PageRank first, then the spectral and community algorithms.

## Context

Python has no network module although `algorithms.toml` has ten `network.*` preview ids. This task follows network-026, which moves the checks onto the models and settles the settings names; the Python names follow Python conventions and do not wait on further Rust spelling changes (decided 2026-12-12 after the external review).

Order the work so each pass is usable on its own:

1. Distance measures (`diameter`, `eccentricity`, `closeness`, `betweenness`) and PageRank.
2. Eigenvector, Katz and HITS, then Louvain and Leiden.

Follow `path-search-007`: the one extension shares `Graph` and `Digraph` between modules (ADR 0003), so a graph built in `campion.graph` passes straight into `campion.network` without copying or rebuilding. Add `bindings/python/src/network.rs` and `bindings/python/campion/network.py`, and keep the `.pyi` stubs in step.

What must be visible in Python:

- Exact rationals (closeness, and any other `Ratio` result) as `fractions.Fraction`, as `bindings/python/src/graph/measures.rs` already does for clustering, so no `i128` part is narrowed.
- The three input semantics stay distinct: distances take the cheapest parallel edge, PageRank and the spectral measures count multiplicity, modularity sums weights (`distance::Instance`, `pagerank::Links`, `modularity::Instance`). The binding documentation shows one small graph with a parallel edge and a loop giving each semantics.
- Overflow of exact shortest-path counts in betweenness is an error. An iteration that stops at its limit is a result with `converged = False`, its `residual` and its `iterations`, as in Rust. The two never share a type or an exception.

Test what crosses the boundary, not the algorithms again: do not port the Rust oracle suite. One example in the docs and tests builds a graph once, runs a distance measure and PageRank on it, and shows an unconverged PageRank result.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] One `campion.graph.Graph` and one `campion.graph.Digraph` each pass, unchanged, into several `campion.network` functions in the same test.
- [x] Closeness returns `Fraction` values equal to Rust's exact ratios.
- [x] Betweenness path-count overflow and an unconverged PageRank are distinct, typed outcomes, and the unconverged result exposes its residual and iteration count.
- [x] The documentation pages gain Python sections, including the shared-graph example with an unconverged result and the parallel-edge and loop example.

## Validation

- Run `just check`.

## Result

Added campion.network: diameter, eccentricity, closeness, betweenness, PageRank, eigenvector, Katz, HITS, Louvain and Leiden on the shared Arc-backed graph handles, GIL released around every solve, exact Fraction closeness, PathCountOverflowError and NotConvergedError, matching stubs, and Python sections on all ten network doc pages.

Validation:

- Worktree verifier: just python exit 0 (861 passed), just rust exit 0; all 11 doc examples run with exact output; values match the CLI tests on the same fixtures. On main after merge, changed lines identical and cargo check -p campion-python passes.
