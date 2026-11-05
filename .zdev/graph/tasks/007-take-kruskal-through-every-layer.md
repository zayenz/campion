+++
schema_version = 1
id = "graph-007"
key = "kruskal"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["graph-002", "graph-003", "graph-004", "graph-005"]
+++
# Take Kruskal through every layer

## Outcome

Kruskal's minimum spanning forest runs through every layer: a checked library function, `campion graph spanning-forest`, a benchmark manifest and a documentation page.

## Context

This is the tracer for the crate, and later algorithm tasks copy its path, so keep each layer plain. Read "Settled decisions" in the [brief](../brief.md), "Maturity" in `docs/architecture.md`, and "Forests, ties and determinism" and "MST certificates and verification" in [spanning-and-connectivity.md](../background/spanning-and-connectivity.md). Union-find is a public building block. Ties are ordered by (cost, edge id), so the forest is unique. An infinite edge is absent. Follow `crates/campion-pbqp/src/runner.rs`, `docs/algorithms/pbqp-brute-force.md` and `crates/campion/tests/registry.rs`. `crates/campion-cli/src/main.rs` assumes one family, so give it a second. The facade gains a `graph` feature, which stays out of the defaults until promotion. The adapter ignores the runner's `format`, and generated instances use `.dimacs`. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md). The solver is `graph.kruskal`, and its `Assignment` is the forest's edge ids.

## Done when

- [ ] `minimum_spanning_forest` returns edge ids on a disconnected graph, generic over `Cost`, using only comparison to choose edges. An infinite edge is absent, and an invalid weight or a wrong-length weight slice is an error.
- [ ] The forest's total weight is computed with an overflow error rather than saturation.
- [ ] An order-only checker accepts every forest Kruskal returns and rejects a non-forest, a non-spanning forest and a heavier forest in tests, and the instance type implements `campion_core::SolutionChecker`.
- [ ] `campion_graph::brute_force` has an oracle over edge subsets, which agrees with Kruskal on small generated graphs. It has an adapter for spanning forests, and `algorithms.toml` lists it as `graph.brute_force` at experimental level, its module checked in `crates/campion/tests/registry.rs`.
- [ ] The edge set is unchanged by repeated calls.
- [ ] `campion graph spanning-forest` solves a `p edge` file through `campion-runner`, and `--json` prints the run record.
- [ ] `benchmarks/graph-kruskal.toml` meets the brief's rule for manifests and runs through `campion-bench`.
- [ ] `docs/algorithms/` has a page for the algorithm, and `campion::graph` reaches it with the feature on.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
