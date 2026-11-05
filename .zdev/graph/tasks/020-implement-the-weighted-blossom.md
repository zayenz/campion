+++
schema_version = 1
id = "graph-020"
key = "weighted-blossom"
area = "graph"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["graph-018", "graph-019", "graph-013"]
+++
# Implement the weighted blossom

## Outcome

The library gives maximum weight matching on general graphs, with an option for maximum cardinality, in Galil's O(n³) form, and every result carries duals that pass the checker.

## Context

This is the area's largest and riskiest task. Read "General weighted", "Integer and float duals" and "Known bugs and subtleties" in [matching.md](../background/matching.md) in full. Van Rantwijk's MIT-licensed description and code, and NetworkX's BSD port, are readable references, with attribution if ported. Store doubled duals, with all duals starting equal, so scale 2 suffices. Use explicit stacks and no hash order. Blossoms use ids n to 2n. Check the input range on entry; the bound for `maxcardinality` must be derived, not assumed. Do not use Blossom V code. In maximum cardinality mode the duals alone do not prove maximum size, as `graph-019` found, so a result also needs a barrier for `check_maximum_cardinality`: the Gallai-Edmonds set of a maximum matching of the finite edges. The adapter, command and manifest are the next task.

## Done when

- [ ] The result agrees with the brute-force oracle on small generated graphs, for negative weights, constant weights, and both modes.
- [ ] Every result passes the dual checker, including on large random graphs of 1000 nodes and 10000 edges.
- [ ] On bipartite graphs, the weight equals the assignment solver's on a matching reduction, which is the cross-check.
- [ ] NetworkX's named cases, such as nested and nasty blossoms, are ported as fixtures, and permuted edges give the same weight.
- [ ] Weights that could overflow give an error.

## Validation

- Run `just rust`.
