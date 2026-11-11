+++
schema_version = 1
id = "graph-038"
key = "biconnectivity"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-037"]
+++
# Add bridges, cut vertices and biconnected components

## Outcome

Bridges, cut vertices, biconnected and 2-edge-connected components and the block-cut tree of a `Graph` are available as library functions with an independent checker.

## Context

Stage G8 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11); the [roadmap note](../../_notes/roadmap-2026-11.md), section 1, has the certificate. Use Hopcroft-Tarjan low-points over the visitor from `dfs-events`, by edge id rather than parent node, so a doubled edge is never a bridge. Biconnected components label edges, 2-edge-connected components label nodes, and the block-cut tree has a node per block and per cut vertex. Self-loops are inert ("Representation" in the brief): they cut nothing; document which block, if any, they are reported in. Labels must be deterministic. `random_tree` in `crates/campion-graph/src/generators.rs` gives graphs in which every edge is a bridge. The existing `connectivity` module holds vertex-connectivity builders over flow; give this its own module unless it fits there. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11)).

## Done when

- [ ] An independent checker confirms that removing a reported bridge disconnects its ends (by BFS) and that every non-bridge lies on a cycle the result provides, and it refuses deliberately wrong results.
- [ ] Bridges, cut vertices and both component partitions agree with a brute-force oracle that deletes each edge or node and counts components, on small generated graphs with parallel edges and self-loops.
- [ ] Every edge of a random tree is a bridge, and doubling an edge removes it from the bridges.
- [ ] In the block-cut tree, adjacent nodes are a block and a cut vertex it contains, each cut vertex lies in at least two blocks, and the tree is a forest.
- [ ] A property test shows that permuting the input edges maps the bridges through the inverse edge permutation to the original bridges, leaves the cut vertices unchanged, and leaves both partitions unchanged as sets of members, independent of numeric labels.
- [ ] A path of a million nodes runs without overflowing the stack.

## Validation

- Run `just rust`.
