+++
schema_version = 1
id = "graph-024"
key = "scc"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-007", "graph-012", "graph-010", "graph-006"]
+++
# Add strongly connected components

## Outcome

Strongly connected components, condensation and topological order with a cycle witness are available, with a reusable workspace and masks.

## Context

Read "Traversal and structure" in [algorithm-catalogue.md](../background/algorithm-catalogue.md). Use iterative Tarjan with explicit frames: it is the most reused algorithm in the solvers read, and petgraph's recursive form overflows on deep graphs. `campion graph scc` reads `p sp` files and ignores the weight field. Its recorded cost is the component count. Component numbering must be deterministic. The node and edge view comes from `matching-repair`. Follow the path `kruskal` set: adapter, command, its own manifest and a documentation page. The stage's promotion task records results and adds the registry entry. Apply "Benchmarks", "Recorded cost" and "Solver ids" from the [brief](../brief.md).

## Done when

- [x] The result agrees with a reachability oracle on small generated digraphs.
- [x] A path of a million nodes runs without overflowing the stack.
- [x] Topological order is valid on generated DAGs, and a cycle witness on other graphs is a real cycle.
- [x] The condensation is a DAG, and a mask hides nodes and edges from the result.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] A property test shows that permuting the input edges leaves the component count unchanged.
- [x] `campion graph scc` works on a `p sp` file. An adapter, a command, a manifest of its own and a documentation page exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to the promotion task.

## Result

Added iterative Tarjan with condensation, topological order with a cycle witness, a reusable workspace, masks, an independent checker, a runner adapter, a command, a manifest and a page. Self-loops are inert. Independent verification passed after correcting the checker explanation.

Validation:

- just rust\njust bench benchmarks/graph-scc.toml\njust check\njust msrv\nzdev check graph --format json\ngit diff --check
