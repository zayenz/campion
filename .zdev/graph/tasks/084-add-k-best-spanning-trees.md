+++
schema_version = 1
id = "graph-084"
key = "k-best-spanning-trees"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["graph-101"]
+++
# Add k-best spanning trees

Parked: no caller needs ranked spanning trees, and a second k-best family would multiply binding and promotion work before k-best assignment reaches preview (external review of 2026-12-12). Reconsider when a caller or benchmark needs ranked spanning trees, after k-best assignment (graph-069) is preview.

## Outcome

A library function returns the k cheapest distinct spanning trees of a graph in order of cost.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Partition the solution space by forced and forbidden edges, as Murty does for assignments, over Kruskal (`graph-007`) (Gabow). `spanning.rs` takes no mask or view: forbid an edge by giving it infinite weight, following "Infinity" in the brief. Negative infinity is refused, so forcing edges needs a new internal entry point that starts from a union-find in which the forced edges are already joined. `minimum_spanning_forest` returns a forest, so discard a partition whose result does not span. Distinctness is by edge-id set, so parallel edges give distinct trees. Ties order by (cost, edge ids), following "Ties" in the brief. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [ ] Returned trees are spanning, distinct and in non-decreasing cost order, checked independently.
- [ ] On small generated graphs the k costs equal the k smallest found by brute-force enumeration.
- [ ] Asking for more trees than exist returns all of them.

## Validation

- Run `just rust`.
