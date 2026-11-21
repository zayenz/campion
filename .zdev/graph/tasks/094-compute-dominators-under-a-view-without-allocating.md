+++
schema_version = 1
id = "graph-094"
key = "dominator-workspace"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = ["graph-050"]
+++
# Compute dominators under a view without allocating

## Outcome

A dominator workspace computes the immediate dominators of what a view shows of a digraph from a root, with no allocation per call once warm, and gives the same dominators as graph-050's function on the visible subgraph.

## Context

Subcircuit, reachability and path propagators in CP solvers recompute dominators on every propagation as arcs disappear from domains (Choco's `PropSubcircuitDominatorFilter`; Una et al., CP 2016, bounded path propagator). vallmo's CP solver will call this the same way, with the digraph built once and removed arcs hidden through a `View`. graph-050 adds dominator trees as a one-shot function; follow the shape of `SccWorkspace` (`crates/campion-graph/src/scc.rs:219`), with the graph-050 function as a wrapper. This is a building block with no command or registry entry of its own.

## Boundaries

- Keep the results of graph-050's function unchanged.

## Done when

- [ ] Once warm, repeated calls under changing views allocate nothing, shown by a test with a counting allocator.
- [ ] On small generated digraphs with random views, immediate dominators equal graph-050's result on the visible subgraph built explicitly, and nodes the view hides or the root cannot reach have none.
- [ ] graph-050's low-high checker accepts every tree the workspace returns.

## Validation

- Run `just rust`.
