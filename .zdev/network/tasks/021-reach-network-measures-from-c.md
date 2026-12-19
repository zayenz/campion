+++
schema_version = 1
id = "network-021"
key = "network-cpp"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["network-017", "network-023", "network-024", "network-026"]
+++
# Reach network measures from C++

## Outcome

Every preview algorithm in `campion-network` is available from `campion/network`, on the same opaque graphs as `campion/graph`, with the same results as Rust, delivered in two passes: distance measures and PageRank first, then the spectral and community algorithms.

## Context

C++ has no network module although `algorithms.toml` has ten `network.*` preview ids. This task follows network-026, which moves the checks onto the models and settles the settings names; the C++ names follow the bridge's conventions and do not wait on further Rust spelling changes (decided 2026-12-12 after the external review).

Order the work so each pass is usable on its own:

1. Distance measures (`diameter`, `eccentricity`, `closeness`, `betweenness`) and PageRank.
2. Eigenvector, Katz and HITS, then Louvain and Leiden.

Follow `path-search-008`: the existing opaque `Graph` and `Digraph` handles pass across modules, workspaces are opaque handles, and errors are result types. Add `bindings/cpp/src/network.rs`, run `just ffi-generate`, and commit the generated headers with the bridge.

What must be visible in C++:

- Exact rationals as numerator and denominator pairs, as `bindings/cpp/src/graph/measures.rs` does with `ffi::Ratio`. Closeness parts are Rust `i128`; a part outside `int64_t` is a distinct error, never narrowed.
- The three input semantics stay distinct: distances take the cheapest parallel edge, PageRank and the spectral measures count multiplicity, modularity sums weights. The documentation shows one small graph with a parallel edge and a loop giving each semantics.
- Overflow of exact shortest-path counts in betweenness is an error. An iteration that stops at its limit is a result with its convergence flag, residual and iteration count, as in Rust. The two are distinct outcomes.

Test what crosses the boundary, not the algorithms again: do not port the Rust oracle suite. One example in the docs and ctest builds a graph once, runs a distance measure and PageRank on it, and shows an unconverged PageRank result.

## Done when

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] One `Graph` and one `Digraph` handle each pass into several `campion/network` functions in the same test, and a workspace is reused across solves through its handle.
- [x] Closeness returns numerator and denominator pairs equal to Rust's exact ratios, and a part outside `int64_t` is a distinct error.
- [x] Betweenness path-count overflow and an unconverged PageRank are distinct outcomes, and the unconverged result exposes its residual and iteration count.
- [x] The generated headers are committed, and the documentation pages gain C++ sections, including the shared-graph example with an unconverged result.

## Validation

- Run `just check`.

## Result

All ten campion-network preview solvers reachable from C++ under campion::network through workspace handles (solve overloaded on Graph/Digraph where Rust accepts both), owning result copies, option structs with Rust defaults, checked int64 ratios (OutOfRange), one NetworkError enum with Panic; ctest on committed fixtures matching the CLI tests; generated headers; C++ sections on all ten network doc pages.

Validation:

- Worktree verifier: just cpp exit 0 (ffi-check identical, 17/17 ctests), just rust exit 0; three doc examples compiled and run; on main after the auto-merge with network-028, changed lines identical and cargo check -p campion-ffi passes.
