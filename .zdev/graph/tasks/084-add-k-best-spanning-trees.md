+++
schema_version = 1
id = "graph-084"
key = "k-best-spanning-trees"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = []
+++
# Add k-best spanning trees

Unparked by the user on 2026-12-29 (graph-101): the classical toolbox wants ranked spanning trees without waiting for a caller, and k-best assignment (graph-069) is now preview.

## Outcome

A library function returns the k cheapest distinct spanning trees of a graph in order of cost.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Partition the solution space by forced and forbidden edges, as Murty does for assignments, over Kruskal (`graph-007`) (Gabow). `spanning.rs` takes no mask or view: forbid an edge by giving it infinite weight, following "Infinity" in the brief. Negative infinity is refused, so forcing edges needs a new internal entry point that starts from a union-find in which the forced edges are already joined. `minimum_spanning_forest` returns a forest, so discard a partition whose result does not span. Distinctness is by edge-id set, so parallel edges give distinct trees. Ties order by (cost, edge ids), following "Ties" in the brief. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [x] Returned trees are spanning, distinct and in non-decreasing cost order, checked independently.
- [x] On small generated graphs the k costs equal the k smallest found by brute-force enumeration.
- [x] Asking for more trees than exist returns all of them.

## Validation

- Run `just rust`.

## Result

campion_graph::spanning::k_best_spanning_trees lists the k cheapest distinct spanning trees by weight and then edge ids, with a best-swap partition instead of the internal Kruskal entry point the task's Context named. A brute-force oracle lists the same trees for the tests.

Validation:

- Independent review PASS with no findings: 54,000 random multigraphs and 60 larger graphs compared with an outside enumerator, 0 mismatches
- cargo test --workspace: everything passed except campion-bench's the_subset_dp_manifest_holds_checked_results, which reached its 60 s wall-clock limit at load about 200; run alone on the same head it passed in 53.5 s with 7.4 s of CPU
- Focused spanning tests on the branch rebased onto bec5374a
