+++
schema_version = 1
id = "graph-001"
key = "graph-types"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-graph with Graph and Digraph

## Outcome

A new `campion-graph` crate gives callers immutable `Graph` and `Digraph` types with dense ids, built from edge arrays or a builder.

## Context

Read "Representation" in the [brief](../brief.md) and the design under "(a) Recommended design" in [representation.md](../background/representation.md), which has signature sketches. Copy the crate shape from `crates/campion-pbqp/Cargo.toml` as far as this task needs it. Later tasks add the `formats`, `generators` and `runner` features.

## Done when

- [x] `Graph::from_edges` and `Digraph::from_edges` build a graph from node count and endpoint arrays, and reject an out-of-range endpoint with an error.
- [x] A builder with `add_nodes` and `add_edge` gives the same graph as `from_edges` for the same edges.
- [x] `ArcId` gives the reverse arc with `a ^ 1` and the edge with `a >> 1`, and edge ids stay in input order whatever the endpoints are.
- [x] A node's neighbours and arcs are sorted by head, then arc id, and `Digraph` gives out-arcs, in-arcs and all arcs of a node.
- [x] Tests cover parallel edges, self-loops, an empty graph and isolated nodes.
- [x] `crates/campion-graph/Cargo.toml` has `publish = false`, as the brief's "Publishing" decision says.

## Validation

- Run `just rust`.

## Result

Added campion-graph with immutable Graph and Digraph on dense ids, built from edge arrays or GraphBuilder, with reverse-paired arcs and head-then-arc-id adjacency.

Validation:

- just rust exit 0 (independent verifier)
- just check exit 0 (independent verifier)
- just msrv exit 0 (independent verifier)
- git diff --check and zdev check graph exit 0
