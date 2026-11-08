+++
schema_version = 1
id = "pbqp-017"
key = "rii"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "core"
blocked_by = ["pbqp-016"]
+++
# Add RII with a matrix arena

## Outcome

RII eliminates degree-2 nodes, creating matrices in a per-worker arena released on undo, so series-parallel instances are solved exactly by reductions.

## Context

RII eliminates a degree-2 node by adding a matrix to the edge between its neighbours, creating that edge if needed. Created matrices get their metadata from the matrix-metadata function and live in an arena released in LIFO order on undo (D4 in `.zdev/pbqp/brief.md`). The elimination event names the produced edge and matrix, and a created edge maps to the original edges it came from (D19). A series-parallel builder for tests can live in the test code.

## Boundaries

- Do not add RM or RN.

## Done when

- [x] On generated series-parallel instances (treewidth ≤ 2), reductions alone reach the empty graph, and backpropagation gives a brute-force-optimal solution that the checker accepts.
- [x] On generated general instances, the optimum is preserved after RII in the same sense as the basic-reductions task.
- [x] Undoing to a mark taken before reduction restores the state exactly, including the arena.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

RII eliminates degree-2 nodes. It joins the two neighbours with a new edge whose matrix is the least cost through the node plus the current cost of any live edge already joining them, which it disconnects. The new kernel operation create_edge stores created edges and their metadata in a per-worker arena that undo releases in LIFO order. A created edge starts with zero Δ and maps to the sorted union of the original edges it replaces (D19). The elimination event carries the produced matrix, and a new EdgeCreated event reports each new edge. Series-parallel instances (partial 2-trees) reduce to the empty graph, and backpropagation gives a brute-force-optimal solution that the checker accepts. General instances keep their optimum, and undo restores the state exactly, including the arena.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification (codex gpt-6.1-sol)
