+++
schema_version = 1
id = "graph-007"
key = "kruskal"
area = "graph"
status = "done"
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

- [x] `minimum_spanning_forest` returns edge ids on a disconnected graph, generic over `Cost`, using only comparison to choose edges. An infinite edge is absent, and an invalid weight or a wrong-length weight slice is an error.
- [x] The forest's total weight is computed with an overflow error rather than saturation.
- [x] An order-only checker accepts every forest Kruskal returns and rejects a non-forest, a non-spanning forest and a heavier forest in tests, and the instance type implements `campion_core::SolutionChecker`.
- [x] `campion_graph::brute_force` has an oracle over edge subsets, which agrees with Kruskal on small generated graphs. It has an adapter for spanning forests, and `algorithms.toml` lists it as `graph.brute_force` at experimental level, its module checked in `crates/campion/tests/registry.rs`.
- [x] The edge set is unchanged by repeated calls.
- [x] `campion graph spanning-forest` solves a `p edge` file through `campion-runner`, and `--json` prints the run record.
- [x] `benchmarks/graph-kruskal.toml` meets the brief's rule for manifests and runs through `campion-bench`.
- [x] `docs/algorithms/` has a page for the algorithm, and `campion::graph` reaches it with the feature on.
- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

Kruskal's minimum spanning forest runs through every layer: a public union-find, a checked library function with a solution checker, a brute-force oracle, the graph.kruskal runner, campion graph spanning-forest, a benchmark manifest and a documentation page.

Validation:

- just rust passed
- just bench benchmarks/graph-kruskal.toml passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent review: first verifier's two P2 findings corrected; focused recheck closed both, with 8,424,046 subset folds and 30,000 oracle cases finding no non-finite result. Its one P3 about target/tmp/saved_failure.proptest-regressions was overturned: ignored build output written deliberately by the committed campion-testkit test, not this task's work.
