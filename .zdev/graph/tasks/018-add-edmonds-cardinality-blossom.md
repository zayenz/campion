+++
schema_version = 1
id = "graph-018"
key = "edmonds"
area = "graph"
status = "done"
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

- [x] The result agrees with a brute-force oracle on small generated graphs, including NetworkX's named blossom shapes, ported as fixtures with their source noted.
- [x] The Gallai-Edmonds witness passes an independent Tutte-Berge check on every result.
- [x] On bipartite graphs the size equals Hopcroft-Karp's, which is the cross-check.
- [x] A warm start from a partial matching gives the same size as a cold start, and the workspace allocates nothing once warmed up.
- [x] Large random graphs and permuted edges give the same size on repeated runs.
- [x] `campion graph matching` works on a `p edge` file. An adapter, a command, a manifest of its own and a documentation page exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

Added maximum cardinality matching on general graphs with implicit blossoms, a Gallai-Edmonds witness checked through Tutte-Berge, a warm start, adapter, command, manifest and page. The full review's two findings were confirmed and fixed: a seeded solve now warms the greedy-start buffers, and a fixture comment no longer claims a blossom. Hopcroft-Karp's repair had the same warm-up gap and got the same fix.

Validation:

- just rust passed after the corrections
- just bench benchmarks/graph-edmonds.toml: all optimal, no contradiction (dirty warning expected)
- just check and just msrv passed before the corrections; the verifier reran them
- Exhaustive verifier check: all 33,868 simple graphs through six nodes, three start modes
- Focused recheck passed, snapshot compare equal:true
