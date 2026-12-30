+++
schema_version = 1
id = "graph-085"
key = "k-best-arborescences"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = []
+++
# Add k-best arborescences

Unparked by the user on 2026-12-29 (graph-101): the classical toolbox wants ranked arborescences without waiting for a caller, and k-best assignment (graph-069) is now preview.

## Outcome

A library function returns the k cheapest arborescences of a digraph from a root, in order of cost.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Camerini, Fratta and Maffioli's partitioning over Tarjan's arborescence (`graph-025`), forbidding an arc by giving it infinite weight, following "Infinity" in the brief; `arborescence.rs` takes no mask or view. Force an arc (u, v) by giving every other arc into v infinite weight; contraction does not force an arc. Distinctness is by arc-id set. Ties order by (cost, edge ids), following "Ties" in the brief. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [x] Returned arborescences span from the root, are distinct and in non-decreasing cost order, checked independently.
- [x] On small generated digraphs the k costs equal the k smallest found by brute-force enumeration.
- [x] Asking for more arborescences than exist returns all of them.

## Validation

- Run `just rust`.

## Result

campion_graph::arborescence::k_best_arborescences lists the k cheapest arborescences from a root by weight and then edge ids. It decides arcs in ascending id order over the Tarjan solve and skips solves by a dual bound, because the plain partition named in the task's Context gives the wrong tie order.

Validation:

- Independent review PASS with no required corrections: 239,708 lists on 28,000 digraphs compared with an outside enumerator, 0 mismatches
- just rust exit 0 on the reviewed head, 4,639 tests
- After the rebase: clippy with all features and both k-best test files
