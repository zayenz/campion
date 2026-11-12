+++
schema_version = 1
id = "path-search-011"
key = "girth"
area = "path-search"
status = "done"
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

- [x] The girth equals a brute-force cycle enumeration's on small generated graphs and digraphs.
- [x] A test checks from the input that the witness is a cycle of the reported length that reuses no edge.
- [x] A forest or a DAG gives no cycle.
- [x] A property test shows that permuting the edges leaves the girth unchanged.

## Validation

- Run `just rust`.

## Result

Added shortest_cycle and shortest_directed_cycle girth searches with witnesses, using a BFS from every node in O(nm) with documented multigraph rules, plus brute-force girth oracles and property tests.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs); all 9 tests in tests/girth.rs and the girth doctest passed; independent verification passed.
