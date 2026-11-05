+++
schema_version = 1
id = "graph-020"
key = "weighted-blossom"
area = "graph"
status = "done"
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

- [x] The result agrees with the brute-force oracle on small generated graphs, for negative weights, constant weights, and both modes.
- [x] Every result passes the dual checker, including on large random graphs of 1000 nodes and 10000 edges.
- [x] On bipartite graphs, the weight equals the assignment solver's on a matching reduction, which is the cross-check.
- [x] NetworkX's named cases, such as nested and nasty blossoms, are ported as fixtures, and permuted edges give the same weight.
- [x] Weights that could overflow give an error.

## Validation

- Run `just rust`.

## Result

Added maximum weight and maximum cardinality matching on general graphs as a port of van Rantwijk's mwmatching.py, in O(n(n^2 + m)) time, with duals that pass the graph-019 checker and a barrier from Edmonds on the finite edges. The full review's three findings were confirmed and fixed: a graph of 2^31 nodes or more now panics before any state changes, step 2 of the range derivation has the condition it needs, and the result docs say what the duals prove in each mode. Open for the user before any release: the 2013 source file carries no licence of its own, and the MIT grant covers only the author's later rewrite.

Validation:

- just rust passed after the corrections
- just check and just msrv passed before the corrections; the verifier reran them
- Verifier: 12,000 multigraphs in both modes with exact arithmetic and full slack scans, 20,000 mixed-scale f64 cases, eight mutations all caught
- Focused recheck passed, snapshot compare equal:true
