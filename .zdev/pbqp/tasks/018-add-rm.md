+++
schema_version = 1
id = "pbqp-018"
key = "rm"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "core"
blocked_by = ["pbqp-017"]
+++
# Add RM

## Outcome

RM merges a node into a neighbour across a functional edge, and backpropagation handles it.

## Context

RM is Buchwald, Zwinkau & Bersch's functional merge (CC 2011), summarised in [the reference implementations](../background/reference-implementations.md). The functional flags come from the matrix-metadata task; check the live part when the rule runs, as RE does. Created matrices use the RII arena, and events and edge mapping follow D19 in `.zdev/pbqp/brief.md`.

## Boundaries

- Do not add RN.

## Done when

- [x] On an instance with a functional edge, RM fires and the result stays brute-force optimal.
- [x] On generated general instances, the optimum is preserved after RM in the same sense as the basic-reductions task.
- [x] Undoing to a mark taken before RM restores the state exactly.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

RM merges a node of degree 3 or more into a neighbour that determines its option across an edge that is functional on its live part, using the metadata flag when it applies. It folds the determining edge into the neighbour with RI's EPT fold. It then rebuilds each other edge of the node, together with any parallel edge from the neighbour, as a created edge from the neighbour, using replace_edges and the RII arena. EliminationRule::Merge records the determining edge and the created edges, and the NodeEliminated event now carries every produced edge's endpoints and matrix (ProducedEdges), which names all neighbours (D19). Backpropagation recovers the merged node's option through the folded edge. Tests cover a hand-built functional K4, a case where only the live part is functional, and a property over generated instances with functional edges. They check the brute-force optimum, the checker and exact undo.

Validation:

- just check
- just msrv
- zdev check pbqp --format json
- git diff --check
- independent verification and focused recheck (codex gpt-6.1-sol)
