+++
schema_version = 1
id = "graph-050"
key = "dominators"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-037"]
+++
# Add dominator trees with a low-high certificate

## Outcome

`campion graph dominators` returns the immediate dominator of every node reachable from a root, with a low-high order that an independent checker verifies in linear time.

## Context

Stage G10 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Use simple Lengauer-Tarjan or Semi-NCA, which Georgiadis et al. (JGAA) found most consistently fast, on a DFS from `dfs-events`, with `Digraph::in_arcs` for predecessors. The certificate is a low-high order (arXiv 1210.8303), with which a checker confirms a dominator tree without computing dominators itself. Unreachable nodes have no dominator. The root defaults to the first node and `--root` sets it. Reads `p sp` and ignores weights. The problem has no objective, so record a summary as `graph.scc` does, for example the sum of dominator-tree depths, checked for overflow; state the choice on the page. Solver id `graph.dominators`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX's `immediate_dominators` gives the reference.

## Done when

- [x] An independent checker confirms a dominator tree from its low-high order, and refuses deliberately wrong trees and orders.
- [x] Immediate dominators agree with a brute-force oracle that deletes each node and tests reachability, on small generated digraphs with unreachable nodes, parallel arcs and self-loops.
- [x] A path of a million nodes runs without overflowing the stack.
- [x] A property test shows that permuting the input edges leaves every immediate dominator unchanged.
- [x] `campion graph dominators` works on a `p sp` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/graph-dominators.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
- Run `just crosscheck`.

## Result

Added graph.dominators: Lengauer-Tarjan immediate dominators on an explicit-stack DFS, with a low-high order that an independent linear-time checker confirms; adapter for p sp files, campion graph dominators command with --root, its own manifest, documentation page, experimental algorithms.toml entry and crosscheck case against NetworkX.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests including dominators checker, brute-force oracle, million-node path and edge-permutation property tests, rustdoc)
- just bench benchmarks/graph-dominators.toml: all three instances optimal, no contradiction (dirty-checkout warning expected)
- just crosscheck passed the graph-dominators dominators and depth-sum checks with 0 mismatches
