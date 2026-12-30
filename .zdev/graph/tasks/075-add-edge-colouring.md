+++
schema_version = 1
id = "graph-075"
key = "edge-colouring"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add edge colouring

Unparked by the user on 2026-12-29 (graph-101): the classical toolbox wants edge colouring without waiting for a caller.

## Outcome

`campion graph edge-colouring` colours the edges of a graph with at most maximum degree + 1 colours (Misra-Gries), and a bipartite graph with exactly maximum degree colours.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Misra-Gries for general graphs; for bipartite graphs, Δ colours by König's theorem through matchings (Hopcroft-Karp from `graph-011`) or alternating paths. Misra-Gries's Δ + 1 bound holds for simple graphs only, so a non-bipartite input with parallel edges is rejected with a typed error, while bipartite multigraphs are accepted and coloured with Δ colours. Self-loops are inert. Recorded cost is the colour count; the adapter reports `Optimal` on bipartite input and otherwise `Feasible` with Δ as `lower_bound`. Solver id `graph.edge_colouring`. Add its registry entry at experimental when it lands (AGENTS.md); graph-102 promotes it to preview, and graph-103 and graph-104 bind it. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX has no edge colouring, so the case checks the colouring is proper and within maximum degree + 1 using NetworkX's degrees.

## Done when

- [x] A checker refuses an improper edge colouring and a wrong colour count.
- [x] Every simple generated graph is coloured properly with at most Δ + 1 colours, every bipartite graph, including bipartite multigraphs, with exactly Δ, and a non-bipartite graph with parallel edges is rejected with a typed error.
- [x] A property test shows that permuting the input edges leaves the colour count unchanged.
- [x] `campion graph edge-colouring` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.
- [x] Manifest `known.optimum` values come only from bipartite instances (Δ) or the brute-force oracle; other entries record no optimum.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-edge-colouring.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.

## Result

graph.edge_colouring colours bipartite multigraphs with maximum-degree colours by alternating paths and other simple graphs with at most one more by Misra-Gries; a non-bipartite graph with parallel edges is a typed error. A non-bipartite graph that gets maximum-degree colours is reported Optimal, not Feasible as the task text says, because it meets the lower bound.

Validation:

- Independent review PASS: all simple graphs up to 6 nodes and 300,000 random graphs checked by a separate harness
- just rust: everything passed except campion-bench's the_subset_dp_manifest_holds_checked_results, which reached its 60 s wall-clock limit under load and passed when run alone
- just bench benchmarks/graph-edge-colouring.toml exit 0; the crosscheck in three parts, 0 mismatches
