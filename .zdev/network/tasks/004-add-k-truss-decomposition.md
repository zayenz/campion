+++
schema_version = 1
id = "network-004"
key = "k-truss"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-001"]
+++
# Add k-truss decomposition

## Outcome

`campion-graph` gives each edge its truss number by support peeling, with a peeling certificate and an independent checker, through `graph.k_truss` with a command, a manifest and a documentation page.

## Context

Read Wang and Cheng from the [brief](../brief.md)'s sources and its "Terms and settled decisions". Peel on the simple-graph view from `simple-view`, computing initial supports from it directly by intersecting sorted neighbour lists, and remove pairs in non-decreasing support with a bucket queue. The `graph` area's `degeneracy` task (stage G9) peels k-cores over distinct neighbours in the same way; reuse its bucket queue if it exists by then, otherwise a private one is fine. On a `Digraph` the measure uses the underlying undirected simple graph ("Graph semantics" in the brief). An input edge takes its pair's truss number, and a self-loop has none. A pair in no triangle has truss number 2. The certificate is the peeling order: a checker confirms from the input alone that each pair had support at most k − 2 among the pairs still present when it was removed, and that every pair of each k-truss has support at least k − 2 inside it. The recorded cost is the largest truss number, and 0 for a graph with no pair. Follow the path `scc` set in `graph-024`: an adapter in `crates/campion-graph/src/runner.rs`, a command in `crates/campion-cli/src/main.rs` with a test in `crates/campion-cli/tests/graph.rs`, an arm in `crates/campion-bench/src/main.rs`, a manifest with its test in `crates/campion-bench/src/manifest.rs`, and a page in `docs/algorithms/`. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-graph-measures`.

## Done when

- [x] Truss numbers agree with a brute-force oracle that repeatedly deletes pairs of support below k − 2, on small generated graphs and digraphs including self-loops and parallel edges.
- [x] The checker accepts the solver's certificate and rejects a tampered truss number and a reordered peeling.
- [x] A property test shows that relabelling nodes leaves each edge's truss number exactly unchanged.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion graph k-truss` works on a file. An adapter, `benchmarks/graph-k-truss.toml` and `docs/algorithms/graph-k-truss.md` exist.
- [x] `just crosscheck` compares, for each k up to the largest truss number, the number of edges in the k-truss with NetworkX's `k_truss`, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-k-truss.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-graph-measures`.
- Run `just crosscheck`.

## Result

Add k-truss decomposition on SimpleGraph by Wang-Cheng support peeling with an independent certificate checker, CLI command, runner adapter, bench arm and manifest, crosscheck against NetworkX, and documentation.

Validation:

- just rust: exit 0, all tests pass including truss doctests
- just bench benchmarks/graph-k-truss.toml: exit 0, every contradiction null
- just crosscheck: exit 0, 0 mismatches; k-truss sizes match NetworkX on all three instances
