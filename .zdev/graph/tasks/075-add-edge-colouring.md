+++
schema_version = 1
id = "graph-075"
key = "edge-colouring"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add edge colouring

## Outcome

`campion graph edge-colouring` colours the edges of a graph with at most maximum degree + 1 colours (Misra-Gries), and a bipartite graph with exactly maximum degree colours.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Misra-Gries for general graphs; for bipartite graphs, Δ colours by König's theorem through matchings (Hopcroft-Karp from `graph-011`) or alternating paths. Misra-Gries's Δ + 1 bound holds for simple graphs only, so a non-bipartite input with parallel edges is rejected with a typed error, while bipartite multigraphs are accepted and coloured with Δ colours. Self-loops are inert. Recorded cost is the colour count; the adapter reports `Optimal` on bipartite input and otherwise `Feasible` with Δ as `lower_bound`. Solver id `graph.edge_colouring`. G12 work is later and on demand. As a registered algorithm it goes straight to preview at its final module path; `promote-g12` records its figures and adds the registry entry, and bindings follow that. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost", "Solver ids" and "Command line" from the [brief](../brief.md). `benchmarks/crosscheck.py` raises on a manifest whose solver it has no case for, so add a case: NetworkX has no edge colouring, so the case checks the colouring is proper and within maximum degree + 1 using NetworkX's degrees.

## Done when

- [ ] A checker refuses an improper edge colouring and a wrong colour count.
- [ ] Every simple generated graph is coloured properly with at most Δ + 1 colours, every bipartite graph, including bipartite multigraphs, with exactly Δ, and a non-bipartite graph with parallel edges is rejected with a typed error.
- [ ] A property test shows that permuting the input edges leaves the colour count unchanged.
- [ ] `campion graph edge-colouring` works on a `p edge` file. An adapter, a command, a manifest of its own, a documentation page and a `benchmarks/crosscheck.py` case exist.
- [ ] Manifest `known.optimum` values come only from bipartite instances (Δ) or the brute-force oracle; other entries record no optimum.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/graph-edge-colouring.toml`; a dirty-checkout warning is expected here.
- Run `just crosscheck`.
