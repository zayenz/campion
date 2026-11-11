+++
schema_version = 1
id = "graph-088"
key = "treewidth-lower-bounds"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-041", "graph-044"]
+++
# Add treewidth lower bounds

## Outcome

Library functions give the degeneracy and minor-min-width lower bounds on treewidth, and the min-fill and min-degree adapters report the better bound.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Minor-min-width repeatedly contracts a minimum-degree node into its least-degree neighbour and keeps the largest minimum degree seen, on `EliminationGraph` from `tree-decomposition` if it can contract, or a small extension of it. The degeneracy bound comes from `degeneracy`. Exact treewidth stays excluded ("Algorithm set" in the brief). It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [ ] Both bounds are never above a brute-force treewidth on small generated graphs and equal k on k-trees.
- [ ] The min-fill and min-degree adapters report the larger bound as `lower_bound`, and their manifests still run without contradiction.

## Validation

- Run `just rust`.
