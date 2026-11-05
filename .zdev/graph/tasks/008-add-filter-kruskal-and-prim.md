+++
schema_version = 1
id = "graph-008"
key = "filter-kruskal-prim"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-007"]
+++
# Add Filter-Kruskal and Prim

## Outcome

`campion graph spanning-forest --algorithm` also offers Filter-Kruskal and Prim, which return exactly Kruskal's edges, and a dense form of Prim serves complete graphs.

## Context

See "Undirected MST" and "Measured evidence" in [spanning-and-connectivity.md](../background/spanning-and-connectivity.md). The 4-ary heap is a public building block, because `campion-path-search` reuses it for Dijkstra. The dense form takes a row-major `n × n` cost slice rather than a `Graph`, so it has no edge ids: it returns a parent per node. It is a library function with no command or solver id of its own. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry.

## Done when

- [x] Kruskal, Filter-Kruskal and heap Prim return the same edge ids on generated graphs, ties included, which is their cross-check.
- [x] On generated complete graphs, dense Prim's parents, mapped to edges, have the same total weight as Kruskal's forest.
- [x] The heap has its own property test against a sorted list.
- [x] Each solver has a manifest, and the documentation page says when to choose each algorithm.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifests; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

campion graph spanning-forest --algorithm also offers Filter-Kruskal and Prim, which return Kruskal's exact edges; spanning::dense_prim serves complete graphs; FourAryHeap is a public building block; each solver has a manifest and a page.

Validation:

- just rust passed
- just bench benchmarks/graph-filter-kruskal.toml passed
- just bench benchmarks/graph-prim.toml passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed with no findings; boundary probes and four injected defects covered ties, multigraphs, infinite edges, signed zeros, overflow and dense matrix sizes
