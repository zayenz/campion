+++
schema_version = 1
id = "flow-011"
key = "ssp-borrowed"
area = "flow"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = []
+++
# Re-solve min-cost flow over borrowed arc data from the previous flow

## Outcome

The SSP workspace solves a network given as a borrowed `Digraph` with caller-owned slices of lower bounds, capacities, costs and supplies, and re-solves from its previous flow and potentials after capacities fall or costs change, with no allocation per call once warm.

## Context

"Embedding" in the brief promises SSP for vallmo's cost-GCC, a propagator that re-solves a min-cost flow on every propagation as domains remove arcs and the cost bound tightens, and filters with potentials and reduced costs (Schmied and Régin, CP 2024). Two things block that today. `Network::new(Digraph, Vec, Vec)` (`crates/campion-flow/src/network.rs:144`) owns its graph and has no mutators, so every change means cloning the `Digraph` and rebuilding; the allocation test does that outside the measured region (`crates/campion-flow/tests/ssp_allocation.rs:44`). And `solve_warm` (`crates/campion-flow/src/ssp.rs:257`) keeps only the potentials, restarting the flow from the lower bounds. The assignment workspace (`crates/campion-graph/src/assignment/workspace.rs`, graph-064) is the precedent: it takes its input by reference and repairs the previous solution after changes. Keep "Overflow and numbers" and "Certificates" from the brief; input checks may run on every call.

## Boundaries

- Keep `Network`, `solve` and the results of the existing workspace calls unchanged; `Network`-based calls may become wrappers.
- Do not add cost-based filtering or any other constraint-propagation rule; that belongs to vallmo.

## Done when

- [x] Once warm, a solve and a re-solve over borrowed data allocate nothing, with the network built before measuring and never rebuilt, shown by a test with a counting allocator.
- [x] A differential test applies random sequences of capacity decreases, capacity increases and cost changes to generated networks, including changes that make the network unbounded and changes after an unbounded or infeasible result. Every re-solve gives the outcome of a solve from scratch: an optimum with potentials the optimality checker accepts, an infeasibility cut the checker accepts, or an unbounded outcome whose feasible base flow and negative cycle the checker accepts.
- [x] A re-solve after one arc closes performs fewer augmentations than a solve from scratch, shown by a counter.

## Validation

- Run `just rust`.

## Result

NetworkView borrows a Digraph and caller-owned supply, lower-bound, capacity and cost slices with the same checks as Network::new; SspWorkspace::solve_view and reoptimise solve a view, and reoptimise restarts from the held flow clamped into the new bounds and the held potentials, falling back to lower bounds or zero potentials when they cannot be used. Network, solve, solve_warm and the workspace solve keep their results.

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests, clustering-feature runs and rustdoc -D warnings
- Counting-allocator test shows a warm reoptimise and solve_view over changed borrowed data allocate nothing
- Differential test of 320 networks with 10 random capacity and cost changes each matches solves from scratch, with every outcome accepted by the optimality, infeasibility or unboundedness checker
