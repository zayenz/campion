+++
schema_version = 1
id = "network-002"
key = "triangles"
area = "network"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["network-001"]
+++
# Count triangles and clustering coefficients

## Outcome

`campion-graph` counts triangles per node and in total, and gives local and average clustering and transitivity, through `graph.triangles` with a command, a manifest and a documentation page.

## Context

Read "Terms and settled decisions" and "Testing" in the [brief](../brief.md), and Ortmann and Brandes 2014 from its sources. Count on the simple-graph view from `simple-view`: orient each pair from lower to higher (degree, id) and intersect sorted out-lists, the edge iterator. A node iterator over the same view is the second algorithm that preview's cross-check asks for ("Maturity" in the `graph` [brief](../../graph/brief.md)). Counts are exact integers. Local clustering and transitivity are exact rationals with an f64 convenience; average clustering is an f64 summed in node-id order from the exact local values, an exception the brief's "Exactness" accepts. On a `Digraph` every measure here uses the underlying undirected simple graph, as "Graph semantics" in the brief says. An empty graph has no triangles, and Campion defines its average clustering and transitivity as zero; NetworkX's `average_clustering` raises on an empty graph, so the cross-check skips that case. The adapter reads `p edge` files for now, and `network-formats` adds the network layouts. The recorded cost is the triangle count, and the certificate is each node's count. Follow the path `scc` set in `graph-024`: an adapter in `crates/campion-graph/src/runner.rs`, a command in `crates/campion-cli/src/main.rs` with a test in `crates/campion-cli/tests/graph.rs`, an arm in `crates/campion-bench/src/main.rs`, a manifest with its test in `crates/campion-bench/src/manifest.rs`, and a page in `docs/algorithms/`. Apply "Recorded cost" in the brief: the summary is narrowed to `i64` by a checked conversion, an overflow is an error, and the full result stays in the library result. The registry entry and the measured figures belong to `promote-graph-measures`. Add a `graph.triangles` arm to `benchmarks/crosscheck.py`, which already reads every `benchmarks/graph-*.toml` manifest, and extend `campion graph statistics` from `simple-view` with clustering and transitivity.

## Done when

- [x] Edge-iterator and node-iterator counts agree with each other and with a brute-force oracle over node triples on small generated graphs and digraphs, including self-loops and parallel edges, which change no count.
- [x] Local clustering, average clustering and transitivity agree with oracles written from the definitions, and a node of degree below two has clustering zero, as in NetworkX.
- [x] A count or recorded cost that would overflow is an error, never a wrap.
- [x] A property test shows that relabelling nodes permutes the result: exactly for integer and rational outputs, and within a stated tolerance for floating outputs.
- [x] The counting workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion graph triangles` works on a `p edge` file. An adapter, `benchmarks/graph-triangles.toml` meeting "Benchmarks" in the `graph` [brief](../../graph/brief.md), and `docs/algorithms/graph-triangles.md` exist.
- [x] `just crosscheck` compares per-node and total triangle counts with NetworkX's `triangles` on the manifest's instances, and local and average clustering and transitivity from `campion graph statistics` with NetworkX's `clustering`, `average_clustering` and `transitivity`, with no mismatch.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-triangles.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-graph-measures`.
- Run `just crosscheck`.

## Result

Count triangles per node and in total with the edge iterator over the (degree, id) orientation, with a node iterator as an independent second algorithm, and give exact local clustering and transitivity with an f64 average clustering. Add the EdgeIterator adapter, the campion graph triangles command, clustering and transitivity in campion graph statistics, a graph-triangles manifest, a crosscheck arm and an algorithm page.

Validation:

- just rust passed; just bench benchmarks/graph-triangles.toml exited 0 with no contradictions; just crosscheck exited 0 with 0 mismatches. Independently verified against snapshot Wd687bf926912ad93.
