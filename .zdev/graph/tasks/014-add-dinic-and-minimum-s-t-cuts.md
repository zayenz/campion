+++
schema_version = 1
id = "graph-014"
key = "dinic"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-007", "graph-010", "graph-006"]
+++
# Add Dinic and minimum s-t cuts

## Outcome

Maximum flow by Dinic and minimum s-t cuts work on `Graph` and `Digraph`, with a reusable workspace and an independent flow and cut checker.

## Context

Read "Maximum flow", "Minimum s-t cuts", "Numeric contract" and "(b) What this needs from the graph representation" in [flows-and-cuts.md](../background/flows-and-cuts.md), and the disagreement on arc addressing at the end of "(a) Recommended design" in [representation.md](../background/representation.md). Residuals live in the workspace, indexed by `ArcId`, with `a ^ 1` for the reverse. An undirected edge is one arc pair with capacity on both sides. A directed edge has capacity 0 on its reverse. Flows are read from the reverse arc, because infinity minus infinity is undefined. Apply "Infinity" and "Overflow" from the brief. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [ ] A brute-force oracle over node subsets agrees on the minimum cut value on small generated graphs, directed and undirected.
- [ ] The checker confirms conservation, capacity and that flow value equals cut value, and rejects tampered flows and cuts.
- [ ] The workspace returns the closest cut to the source and to the sink, and reports whether the minimum cut is unique.
- [ ] An all-infinite s-t path gives an infeasible outcome, and capacities that could overflow give an error.
- [ ] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [ ] `campion graph max-flow` works on a `p max` file. An adapter, a command, a manifest of its own and a documentation page exist.
- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.
