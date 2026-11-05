+++
schema_version = 1
id = "graph-002"
key = "traversal"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["graph-001"]
+++
# Add traversal, components and the bipartite test

## Outcome

Callers can run BFS with levels and iterative DFS, find connected components, and test bipartiteness with `Sides` or an odd cycle as witness.

## Context

These are building blocks with no registry entry or command. DFS must use an explicit stack, because recursion overflows on deep graphs and petgraph's recursive form is the cautionary example. `Sides` is the checked argument that bipartite matching takes, as the brief's "Representation" says. See "Traversal and structure" in [algorithm-catalogue.md](../background/algorithm-catalogue.md).

## Done when

- [x] BFS gives levels and parents, and DFS gives discovery order and parents, on `Graph` and `Digraph`.
- [x] DFS handles a path of a million nodes without overflowing the stack.
- [x] Components are numbered deterministically by smallest node.
- [x] `two_colour` returns `Sides` for a bipartite graph and an odd cycle otherwise, and a test confirms the returned cycle is a real odd cycle.
- [x] `Sides` built from caller data is checked against the graph and rejected if an edge joins one side.

## Validation

- Run `just rust`.

## Result

Added BFS, iterative DFS, components and two_colour with Sides or an odd cycle; self-loops are inert, as the brief says.

Validation:

- just rust exit 0 (independent verifier)
- just check exit 0 (independent verifier)
- just msrv exit 0 (independent verifier)
- git diff --check and zdev check graph exit 0
