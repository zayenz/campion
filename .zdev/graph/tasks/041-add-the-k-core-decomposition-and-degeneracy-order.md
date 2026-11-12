+++
schema_version = 1
id = "graph-041"
key = "degeneracy"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-040"]
+++
# Add the k-core decomposition and degeneracy order

## Outcome

`campion graph degeneracy` returns every node's core number and a degeneracy order, and a bucket queue is available for later orders.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Batagelj-Zaveršnik peeling in O(m) (arXiv cs/0310049) over a bucket queue, a monotone integer priority queue that maximum cardinality search, min-degree and DSATUR reuse, so make it a crate type beside `FourAryHeap` in `heap.rs`. The certificate is the peeling order, in which every node has at most k later neighbours, together with the k-core, whose minimum degree is k. The clique area uses the order for its initial order and pruning, and the network area uses the k-core. Degree counts distinct neighbours: parallel edges and self-loops add nothing, which keeps the result a property of the simple graph and comparable with NetworkX; `Graph::neighbours` is sorted, so this is cheap. Recorded cost is the degeneracy. Reads `p edge`. Solver id `graph.degeneracy`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `core_number` gives the reference.

## Done when

- [x] An independent checker confirms a claimed degeneracy from its order and core, and refuses deliberately wrong orders, cores and values.
- [x] Core numbers agree with a brute-force oracle over node subsets on small generated graphs, including parallel edges and self-loops.
- [x] The degeneracy of a k-tree is k, and of a complete graph on n nodes is n - 1.
- [x] A property test shows that permuting the input edges leaves every core number unchanged.
- [x] `campion graph degeneracy` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-degeneracy.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Added Batagelj-Zaversnik k-core decomposition and degeneracy order over a new BucketQueue in heap.rs, with an independent checker, brute-force oracle, the campion graph degeneracy command, the graph.degeneracy adapter, its manifest, documentation page and a NetworkX core_number crosscheck case.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, rustdoc -D warnings)
- just bench benchmarks/graph-degeneracy.toml: all three instances optimal with no contradiction (costs 6, 11, 11); dirty-checkout warning expected
- just crosscheck passed with no mismatches; degeneracy and core numbers agree with NetworkX
- git diff --check clean
