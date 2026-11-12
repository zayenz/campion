+++
schema_version = 1
id = "graph-058"
key = "closure-densest"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add maximum-weight closure and densest subgraph builders

## Outcome

Library builders over the Dinic workspace find a maximum-weight closure of a node-weighted digraph and a densest subgraph of a graph, each with its cut as certificate.

## Context

Stage G11 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). Builders over `FlowWorkspace`, like the disjoint-path builders of `graph-016` in `crates/campion-graph/src/connectivity/`. Closure (Picard): arcs from the source to positive nodes, from negative nodes to the sink, and infinite arcs along dependencies; the source side of the minimum cut is the closure. Densest subgraph (Goldberg): a parametric reduction searched over densities as exact fractions of integers, reusing one workspace across the search. Infinity in a flow is an arc that may not be cut ("Infinity" in the brief). It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [x] The closure is closed under the dependency arcs, its weight equals the positive total minus the cut value, and it agrees with a brute-force oracle over node subsets on small generated digraphs.
- [x] The densest subgraph's density, edges over nodes as an exact fraction, agrees with a brute-force oracle over node subsets on small generated graphs, and the cut at that density shows that no denser subgraph exists.
- [x] Weights whose sums could overflow give an error.

## Validation

- Run `just rust`.

## Result

Add maximum-weight closure via Picard's min-cut network and densest subgraph via Goldberg's reduction with Dinkelbach search in campion-graph, with exact integer densities, overflow checks and brute-force property tests.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests including doctests, rustdoc -D warnings)
- Independent verification passed against snapshot W00e212e1709f8951
