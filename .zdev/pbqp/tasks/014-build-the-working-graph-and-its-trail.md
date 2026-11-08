+++
schema_version = 1
id = "pbqp-014"
key = "working-graph"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "core"
blocked_by = ["pbqp-013"]
+++
# Build the working graph and its trail

## Outcome

A solver working graph over an immutable `Instance` holds live domains, merged edges with oriented adjacency and O(1) edge disconnection, and a trail with exact `mark` and `undo_to`.

## Context

This is the structure S1's reductions and S2's search share; read D4, D15, D17 and D18 in `.zdev/pbqp/brief.md`, and §4 of [propagation and bounds](../background/propagation-and-bounds.md), before planning. The graph references the instance's tables and never copies them. Parallel edges are merged into one matrix at setup, and each merged edge maps back to its original edges (D19). Adjacency yields (neighbour, edge, orientation), with orientation as a zero-sized type parameter on edge accessors (D15). Domains use the bitset from the matrix-metadata task. Disconnecting an edge is O(1) and undone in LIFO order. The working graph is `Send` so parallel workers can own one each (D12). Start the module beside `src/brute_force.rs`.

## Boundaries

- Do not add costs, reductions, propagation or search; the ept-kernel task adds Δ, unary costs and c₀.
- Follow D18: no `HashMap` iteration order or randomly seeded hashing in solver state.

## Done when

- [ ] Merging parallel edges preserves every assignment's cost, and each merged edge reports the original edges it came from.
- [ ] Adjacency lists each live edge once per endpoint with the right orientation, and disconnected edges disappear from it.
- [ ] A property test applies random sequences of option removals and edge disconnections, and `undo_to(mark)` returns the graph to a state equal to a clone taken at the mark.
- [ ] A compile-time check shows the working graph is `Send`.

## Validation

- Run `just check`.
- Run `just msrv`.
