+++
schema_version = 1
id = "path-search-011"
key = "girth"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add the girth

## Outcome

`campion-path-search` gives the girth of a graph or digraph, the number of edges in a shortest cycle, with such a cycle as witness.

## Context

The brief's "Additions" make girth a building block, so it has no registry entry, command, manifest or binding (the `graph` brief's "Maturity"). Run a BFS from every node, in O(nm). In `single_source::Cycle` an undirected edge there and back counts as a cycle; a girth cycle never reuses an edge, so on a simple undirected graph it has at least three. Decide how self-loops and parallel edges count, following the roadmap's answer that multigraphs are handled gracefully, and document it.

## Done when

- [ ] The girth equals a brute-force cycle enumeration's on small generated graphs and digraphs.
- [ ] A test checks from the input that the witness is a cycle of the reported length that reuses no edge.
- [ ] A forest or a DAG gives no cycle.
- [ ] A property test shows that permuting the edges leaves the girth unchanged.

## Validation

- Run `just rust`.
