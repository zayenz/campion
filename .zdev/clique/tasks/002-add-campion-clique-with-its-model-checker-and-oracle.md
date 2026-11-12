+++
schema_version = 1
id = "clique-002"
key = "crate"
area = "clique"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-clique with its model, checker and oracle

## Outcome

A new family crate `campion-clique` holds the clique, independent set and vertex cover model, a checker for each, the brute-force oracle `clique.brute_force`, a G(n,p) generator and a runner adapter, reachable as `campion clique solve` on DIMACS `p edge` files.

## Context

This is the area's tracer. Read the [brief](../brief.md), `docs/architecture.md` (Family crates, Maturity) and path-search-001, which added a family crate the same way: the registry entry and test in `crates/campion/tests/registry.rs`, the facade feature `campion::clique` kept out of the defaults, and the oracle at its oracle module path with an experimental entry. The model is a `campion-graph` graph, a solution is a vertex set and the recorded cost is its size (brief); campion-graph's matching adapters show how a maximised size is reported (`crates/campion-graph/src/runner.rs`). `p edge` comes from `campion_graph::formats::edge`. Unlike the graph algorithms, this family honours `Limits` (brief).

## Boundaries

- The crate stays `publish = false` until its first algorithm reaches preview (brief).

## Done when

- [x] The checker accepts cliques, independent sets and vertex covers, rejects non-cliques, non-independent sets, non-covers and out-of-range or repeated vertices, and recomputes the size from the graph alone.
- [x] `clique.brute_force` solves each of the three problems on small graphs and honours `Limits`, and a property test shows permuting vertex ids leaves its optimum unchanged.
- [x] Fixed-seed tests pin the G(n,p) generator's output behind the `generators` feature.
- [x] `campion clique solve` runs the oracle on a `p edge` file for each problem, `algorithms.toml` and the registry test know the crate, and its `Cargo.toml` has `publish = false`.

## Validation

- Run `just rust`.

## Result

Added the campion-clique family crate with the clique, independent set and vertex cover model and checker, the clique.brute_force oracle honouring Limits, a G(n,p) generator, a runner adapter, and the campion clique solve CLI on DIMACS p edge files.

Validation:

- just rust passed: fmt --check, clippy -D warnings, workspace tests and rustdoc -D warnings
- Clique suites passed: model 6, brute_force 8, generators 3, runner 3, doc-tests 5, CLI clique 4
