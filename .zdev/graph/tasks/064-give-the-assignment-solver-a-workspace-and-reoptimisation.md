+++
schema_version = 1
id = "graph-064"
key = "assignment-workspace"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Give the assignment solver a workspace and reoptimisation

## Outcome

An assignment workspace solves dense and sparse problems without allocating per call once warm, and re-solves from its existing potentials after row or column cost changes and newly forbidden pairs.

## Context

Stage GA of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11) ("Assignment embedding") and A1 in the [roadmap note](../../_notes/roadmap-2026-11.md), section 2. `crates/campion-graph/src/assignment/search.rs` holds the shortest-augmenting-path search, and the module documentation in `assignment.rs` gives its contract, range rule and potentials check. Each call allocates today, so vallmo cannot embed it in a propagator and nothing can warm-start it. Follow the shape of `FlowWorkspace` and `SccWorkspace`: owned buffers, a solve, accessors for the last result, and the existing free functions as one-line wrappers. Reoptimisation follows the dynamic Hungarian algorithm (CMU-RI-TR-07-27): after a row's or a column's costs change, or a pair becomes forbidden, repair the potentials so they stay feasible, free the affected pairs and augment only those. Rectangular problems keep condition 3 of the potentials check. `forced-pair-costs`, Murty, vallmo's weighted alldifferent and cost-GCC, and the PBQP clique bound (`.zdev/pbqp/brief.md`) build on this.

## Boundaries

- Keep the results of `minimum_assignment` and `dense_minimum_assignment` unchanged.

## Done when

- [x] Once warm, a solve and each kind of re-solve allocate nothing, shown by a test with a counting allocator.
- [x] A differential test applies random sequences of row changes, column changes and newly forbidden pairs to dense and sparse, square and rectangular instances, and every re-solve gives the cost of a solve from scratch with potentials that `check_potentials` accepts.
- [x] A re-solve after one row change augments only the freed pairs, shown by a search counter as `MatchingWorkspace::searches` does for matching.
- [x] A re-solve that becomes infeasible returns a violator that `check_violator` accepts.

## Validation

- Run `just rust`.

## Result

The assignment solver has reusable dense and sparse workspaces that re-solve after row, column and forbidden-pair changes by repairing the previous matching and potentials, with no allocation once warm. The free functions wrap the workspaces with unchanged results.

Validation:

- just rust passed (stale test binaries reused)
- cargo clippy --workspace --all-targets --locked -- -D warnings passed in a fresh target directory
- cargo test -p campion-graph --locked passed in a fresh target directory (assignment 54, assignment_allocation 5, doctests)
- cargo fmt --all -- --check passed
