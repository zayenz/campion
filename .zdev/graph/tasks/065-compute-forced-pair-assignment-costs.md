+++
schema_version = 1
id = "graph-065"
key = "forced-pair-costs"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["graph-064"]
+++
# Compute forced-pair assignment costs

## Outcome

From an optimal assignment and its potentials, the assignment workspace gives for every pair the optimal cost with that pair forced, on dense and sparse input.

## Context

A2 in the [roadmap note](../../_notes/roadmap-2026-11.md), section 2, and "Assignment embedding" in the brief's [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). One Dijkstra per row on reduced costs from the optimal potentials gives every forced-pair cost in O(n^3) on a dense matrix: forcing i to j costs the optimum plus the reduced cost of (i, j) plus the shortest alternating path that re-covers what the change frees. A forbidden pair, or one whose forcing leaves no complete assignment, costs infinity. Results are a row-major matrix for dense input and a cost per `EdgeId` for sparse input: forcing concerns a specific sparse edge, so unequal-cost parallel edges get their own costs; on rectangular input, forcing applies to pairs of the smaller side. The range rule in `assignment.rs` must still guarantee that no sum saturates. Consumers: vallmo's weighted alldifferent and cost-GCC filtering, `k-best-assignment`, and the QAP and PBQP LAP bounds (`.zdev/pbqp/brief.md`).

## Done when

- [x] Every forced-pair cost equals a forced assignment solved from scratch, with the pair fixed and its row and column removed, on generated dense and sparse, square and rectangular instances, and agrees with brute force on small ones.
- [x] Forbidden pairs and pairs whose forcing leaves no complete assignment report infinity.
- [x] Once warm, computing every forced-pair cost allocates nothing, shown by a test with a counting allocator.
- [x] A sparse instance with unequal-cost parallel edges gives each edge its own forced cost.

## Validation

- Run `just rust`.

## Result

Forced-assignment costs for every edge after a warm solve, computed by an allocation-free detour search in a new forced module; forbidden and stranding pairs give infinity, parallel edges get their own costs

Validation:

- cargo fmt --check passed
- cargo clippy -D warnings passed
- cargo test --workspace --locked passed, including forced-cost property, infeasibility, parallel-edge and allocation tests
- cargo doc with RUSTDOCFLAGS=-D warnings passed
