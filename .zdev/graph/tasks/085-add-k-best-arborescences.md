+++
schema_version = 1
id = "graph-085"
key = "k-best-arborescences"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["graph-101"]
+++
# Add k-best arborescences

Parked: no caller needs ranked arborescences, and a further k-best family would multiply binding and promotion work before k-best assignment reaches preview (external review of 2026-12-12). Reconsider when a caller or benchmark needs ranked arborescences, after k-best assignment (graph-069) is preview.

## Outcome

A library function returns the k cheapest arborescences of a digraph from a root, in order of cost.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Camerini, Fratta and Maffioli's partitioning over Tarjan's arborescence (`graph-025`), forbidding an arc by giving it infinite weight, following "Infinity" in the brief; `arborescence.rs` takes no mask or view. Force an arc (u, v) by giving every other arc into v infinite weight; contraction does not force an arc. Distinctness is by arc-id set. Ties order by (cost, edge ids), following "Ties" in the brief. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [ ] Returned arborescences span from the root, are distinct and in non-decreasing cost order, checked independently.
- [ ] On small generated digraphs the k costs equal the k smallest found by brute-force enumeration.
- [ ] Asking for more arborescences than exist returns all of them.

## Validation

- Run `just rust`.
