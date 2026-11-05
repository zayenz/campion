+++
schema_version = 1
id = "graph-018"
key = "edmonds"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-011"]
+++
# Add Edmonds' cardinality blossom

## Outcome

Maximum cardinality matching on general graphs has implicit blossoms, a warm start and a Gallai-Edmonds witness that proves maximality.

## Context

Read "General cardinality", "Certificates" and "Known bugs and subtleties" in [matching.md](../background/matching.md). This is the O(nm α) form with union-find bases. Blossoms are never contracted in the graph. Use explicit stacks, because nesting depth is O(n). This task has no duals: it establishes the blossom bookkeeping that weighted matching extends. Tests must shuffle edges, because blossom bugs depend on order. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [ ] The result agrees with a brute-force oracle on small generated graphs, including NetworkX's named blossom shapes, ported as fixtures with their source noted.
- [ ] The Gallai-Edmonds witness passes an independent Tutte-Berge check on every result.
- [ ] On bipartite graphs the size equals Hopcroft-Karp's, which is the cross-check.
- [ ] A warm start from a partial matching gives the same size as a cold start, and the workspace allocates nothing once warmed up.
- [ ] Large random graphs and permuted edges give the same size on repeated runs.
- [ ] `campion graph matching` works on a `p edge` file. An adapter, a command, a manifest of its own and a documentation page exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
