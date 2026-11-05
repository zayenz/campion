+++
schema_version = 1
id = "graph-015"
key = "stoer-wagner"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-014"]
+++
# Add Stoer-Wagner

## Outcome

Callers get the global minimum cut of an undirected graph.

## Context

See "Global minimum cut" in [flows-and-cuts.md](../background/flows-and-cuts.md). Contraction is held as node labels inside the algorithm, not as graph mutation. Parallel edges add up. A disconnected graph has a cut of zero. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [x] The result agrees with a brute-force oracle over node subsets on small generated graphs.
- [x] On generated graphs, the value equals the smallest s-t cut from Dinic over all pairs, which is the cross-check.
- [x] The returned side of the cut has the claimed weight when recomputed from the input.
- [x] `campion graph global-min-cut` works on a `p edge` file. An adapter, a command, a manifest of its own and a documentation page exist.
- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [x] An infinite edge is never cut, and if every cut contains one the outcome is infeasible. A negative weight, and weights whose sum could overflow, each give an error.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

campion_graph::cut gives the global minimum cut of an undirected graph by Stoer-Wagner, with a checker, an oracle, the graph.stoer_wagner adapter, campion graph global-min-cut, a ring_of_cliques manifest and a page.

Validation:

- just rust passed
- just bench benchmarks/graph-stoer-wagner.toml passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Independent verifier passed with no findings: agreed with NetworkX push-relabel on 120 multigraphs of 19 to 60 nodes and caught six mutations, including first-phase-only search at the manifest
