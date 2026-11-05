+++
schema_version = 1
id = "graph-015"
key = "stoer-wagner"
area = "graph"
status = "open"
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

- [ ] The result agrees with a brute-force oracle over node subsets on small generated graphs.
- [ ] On generated graphs, the value equals the smallest s-t cut from Dinic over all pairs, which is the cross-check.
- [ ] The returned side of the cut has the claimed weight when recomputed from the input.
- [ ] `campion graph global-min-cut` works on a `p edge` file. An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] An infinite edge is never cut, and if every cut contains one the outcome is infeasible. A negative weight, and weights whose sum could overflow, each give an error.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
