+++
schema_version = 1
id = "clique-001"
key = "bitgraph"
area = "clique"
status = "open"
complexity = "standard"
afk = true
blocked_by = []
+++
# Add BitGraph to campion-graph

## Outcome

`campion-graph` has a `BitGraph`: an undirected simple graph with one adjacency bitset row per node, built from a `Graph`, with neighbourhood intersection, induced subgraphs that map back to the original node ids, and the complement.

## Context

The brief introduces the bitset graph here, as `campion-graph`'s `BitGraph`, because the clique solver is its first consumer; bitset adjacency is what makes BBMC fast (Prosser, https://arxiv.org/abs/1207.4616). The graph brief keeps `Mask` a small bitset of the crate's own with no dependency (`crates/campion-graph/src/mask.rs`) and asks for multigraph input to be handled gracefully, so parallel edges collapse and self-loops drop out of the simple view. It is a building block, so it gets no registry entry, command or manifest (graph brief, Registered or not).

## Boundaries

- No new dependency, and no clique types in campion-graph.

## Done when

- [ ] `BitGraph` builds from a `Graph`, documents how it treats parallel edges and self-loops, and answers adjacency, degree and neighbourhood-intersection queries over word-sized bitsets.
- [ ] Tests on generated graphs show its adjacency equals the `Graph`'s simple view, an induced subgraph equals the restriction with ids mapped back, and the complement holds exactly the missing non-loop pairs, so complementing twice gives the original.

## Validation

- Run `just rust`.
