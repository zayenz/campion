+++
schema_version = 1
id = "graph-044"
key = "tree-decomposition"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-043"]
+++
# Add min-fill and min-degree tree decompositions

## Outcome

`campion graph tree-decomposition` builds a tree decomposition from a min-fill or min-degree elimination order on an `EliminationGraph`, with its width, and an independent validator checks it.

## Context

This is the G9 work that `pbqp-070` used to describe ("pbqp-070" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11) decisions); that task will apply it to the PBQP interaction graph, so the API takes a plain `Graph` and knows nothing of PBQP. `EliminationGraph` is a building block: a mutable adjacency that eliminates a node, adds its fill edges and keeps degrees and fill counts current. MCS-M and the treewidth lower bounds reuse it. Min-degree and min-fill follow Bodlaender-Koster; document the tie-breaking rule. A bag is a node with its later neighbours in the fill graph, and bags are joined into a tree. The validator reads only the original graph and the decomposition: every node in some bag, every edge inside some bag, and the bags holding each node connected in the tree. Width is the largest bag size minus one. On chordal input min-fill adds no fill and its width is exact; min-degree can add fill on chordal input (two K4s joined through a degree-two node), so only its width bound and validity are required there. Recorded cost is the width; the adapter reports `Feasible` with the degeneracy as `lower_bound`. Solver ids `graph.min_fill` and `graph.min_degree`, selected by `--algorithm`, with a manifest each. Reads `p edge`; PACE I/O comes in `pace-format`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: compare the width with NetworkX's `treewidth_min_fill_in` and `treewidth_min_degree`. Widths can depend on tie-breaking, so choose manifest instances whose width does not, such as k-trees and other chordal graphs, and say so in the manifest header, rather than weakening the comparison.

## Boundaries

- General graphs only; no PBQP types in `campion-graph`.

## Done when

- [x] The validator refuses decompositions that miss a node or an edge, that split a node's bags into two subtrees, or whose bags do not form a tree, and accepts every decomposition both orders produce on generated graphs.
- [x] Min-fill adds no fill and its width is exact on chordal graphs and k-trees from `treewidth-generators`, and the fill graph of every order of both heuristics passes the chordal test.
- [x] On small generated graphs the width is never below a brute-force treewidth, the best width over all elimination orders.
- [x] A property test shows that permuting the input edges leaves each order and its width unchanged.
- [x] `campion graph tree-decomposition` works on a `p edge` file with `--algorithm min-fill` and `--algorithm min-degree`. An adapter, a command, a manifest per solver, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-min-fill.toml` and `benchmarks/graph-min-degree.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Added min-fill and min-degree greedy elimination tree decompositions with an independent validator, the graph tree-decomposition command, the GreedyElimination adapter (graph.min_fill, graph.min_degree), benchmark manifests, documentation and a NetworkX crosscheck case.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, docs)
- just bench on graph-min-fill.toml and graph-min-degree.toml exited 0; all six runs optimal
- just crosscheck exited 0 with 0 mismatches; min-fill and min-degree widths match NetworkX
- git diff --check clean
