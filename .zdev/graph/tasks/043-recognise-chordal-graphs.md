+++
schema_version = 1
id = "graph-043"
key = "chordal"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-041"]
+++
# Recognise chordal graphs

## Outcome

`campion graph chordal` decides whether a graph is chordal, with a perfect elimination order or a chordless cycle, and on a chordal graph gives a maximum clique, an optimal colouring and a maximum independent set.

## Context

Stage G9 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); the [roadmap note](../../_notes/roadmap-2026-11.md), section 1, has the certificate. Maximum cardinality search over the bucket queue from `degeneracy`, then the Tarjan-Yannakakis check of the order; when it fails, extract a chordless cycle of length at least four as the witness. On a chordal graph the order gives a maximum clique, an optimal colouring (greedy in reverse order) and a maximum independent set (Gavril) in linear time. `tree-decomposition` uses this test on fill graphs. Sorted adjacency makes clique checks a merge. Parallel edges and self-loops do not change chordality. Recorded cost is the clique number; a non-chordal graph is `Infeasible`, with the cycle as the library witness ("Witnesses" in the brief), so manifest instances are chordal graphs from `treewidth-generators`. Reads `p edge`. Solver id `graph.chordal`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `is_chordal` and `chordal_graph_cliques` give the reference.

## Done when

- [x] An independent checker confirms a perfect elimination order and a chordless cycle, and refuses deliberately wrong ones.
- [x] The verdict agrees with a brute-force search for chordless cycles on small generated graphs, and every random chordal graph and k-tree is recognised.
- [x] On chordal graphs the clique, colouring and independent set pass a checker, the colour count equals the clique size, and both sizes agree with brute force on small graphs.
- [x] A property test shows that permuting the input edges leaves the verdict and the clique number unchanged.
- [x] `campion graph chordal` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-chordal.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Add chordal graph recognition by maximum cardinality search with a perfect elimination order or chordless cycle certificate, a graph-only checker, optimal clique, colouring and independent set on chordal graphs, the graph.chordal adapter, the campion graph chordal command, a benchmark manifest, documentation and a NetworkX crosscheck.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, docs)
- just bench benchmarks/graph-chordal.toml exited 0 with 3 optimal graph.chordal records
- just crosscheck exited 0 with 0 mismatches
