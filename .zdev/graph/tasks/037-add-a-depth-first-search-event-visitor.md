+++
schema_version = 1
id = "graph-037"
key = "dfs-events"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a depth-first search event visitor

## Outcome

An iterative depth-first search over a `Graph` or a `Digraph` reports discover, tree, back, cross and finish events to a caller's visitor, which can stop the search early.

## Context

Stage G8 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11) starts here: bridges, biconnected components, dominators and planarity build on this visitor. `depth_first` in `crates/campion-graph/src/traversal.rs` already keeps one arc iterator per node on the path, so it visits nodes as a recursive search would; generalise that loop rather than writing a second one. Events carry the `ArcId` followed. On a `Graph`, skip only the reverse of the arc that entered a node (`arc.rev()`), not every arc back to the parent node, so a parallel edge shows up as a back arc; `biconnectivity` relies on this. A `Digraph` search follows out-arcs; its non-tree arcs to finished nodes are forward or cross arcs, so either report forward arcs as their own event or document that the cross event covers them. A whole-graph form that restarts at the smallest undiscovered node serves the later users. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Boundaries

- Keep the results of `dfs` and `directed_dfs` unchanged; they may be rebuilt on the visitor.

## Done when

- [x] On generated graphs and digraphs, the discovery order and tree arcs the visitor reports equal the `order` and `parents` of `dfs` and `directed_dfs`.
- [x] A test classifies every arc independently from discovery and finish times and agrees with the reported events: each edge of a `Graph` and each arc of a `Digraph` is reported once, back arcs reach a node on the current path, and each node finishes after its descendants.
- [x] A parallel edge of a `Graph` is reported as a back arc.
- [x] A visitor that asks to stop ends the search at once, and no later event is reported.
- [x] A path of a million nodes is searched without overflowing the stack.

## Validation

- Run `just rust`.

## Result

Added dfs_visit and directed_dfs_visit, which report DfsEvent discover, tree, back, forward, cross and finish events in DFS order, can stop early, and now underlie dfs and directed_dfs.

Validation:

- just rust passed (fmt check, Clippy -D warnings, workspace tests and docs); cargo test -p campion-graph --test traversal passed 28 of 28.
