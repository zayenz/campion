+++
schema_version = 1
id = "pbqp-014"
key = "working-graph"
area = "pbqp"
status = "done"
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

- [x] Merging parallel edges preserves every assignment's cost, and each merged edge reports the original edges it came from.
- [x] Adjacency lists each live edge once per endpoint with the right orientation, and disconnected edges disappear from it.
- [x] A property test applies random sequences of option removals and edge disconnections, and `undo_to(mark)` returns the graph to a state equal to a clone taken at the mark.
- [x] A compile-time check shows the working graph is `Send`.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the crate-private WorkingGraph in working.rs over the immutable Instance: parallel edges merged once at setup behind an Arc (single-source edges reference the instance's normalised matrix; merged ones get a summed matrix and metadata; each lists its source edges), full per-node domain bitsets, oriented adjacency through zero-sized AtFirst/AtSecond orientation types, O(1) swap-remove disconnection, and an enum trail with mark/undo_to that restores state and adjacency order exactly. Compile-time Send check; BTreeMap grouping (no HashMap order).

Validation:

- just check passed
- just msrv passed
- independent verification (Codex gpt-6.1-sol, full review) passed on snapshot Wb6c4260475e6f277
