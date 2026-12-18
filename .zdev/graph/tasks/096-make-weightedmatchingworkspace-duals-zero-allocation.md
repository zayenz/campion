+++
schema_version = 1
id = "graph-096"
key = "weighted-blossom-zero-alloc-duals"
area = "graph"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Make WeightedMatchingWorkspace::duals zero-allocation

## Outcome

A caller can extract the duals of `WeightedMatchingWorkspace` repeatedly without heap allocation once warm, and the weighted-matching checker accepts that form directly. The owned `duals()` method stays for one-shot callers.

## Context

`docs/conventions.md` notes that `WeightedMatchingWorkspace::duals` (`crates/campion-graph/src/matching/weighted_blossom.rs:109–121`) allocates a new `Duals<C>` on every call, which breaks the zero-allocation workspace contract for callers that extract duals in a loop. Solving is already allocation-free; `duals()` copies the doubled node duals and builds one `Vec<NodeId>` per blossom through `for_each_blossom`. Its nested `Duals { doubled_nodes, blossoms: Vec<Blossom { nodes: Vec<NodeId>, dual }> }` (`matching/weighted_check.rs:44–60`) is the public certificate that `check_maximum_weight`, `check_maximum_cardinality` and `check_minimum_perfect` take.

Add a reusable destination that the caller owns and the workspace refills: doubled node duals, blossom duals, and blossom membership as one flat node array with offsets. An allocation-free visitor over the blossoms is an acceptable alternative if it keeps the checker simple. The checker must consume the new form without rebuilding nested vectors; making the owned `Duals<C>` a thin conversion to or from it is fine. The external review of 2026-12-12 judged this worthwhile when duals are extracted repeatedly, with the risk of widening a public proof type for a cold path, so keep the addition to one type.

## Boundaries

- Keep `duals()` and `Duals<C>` working for existing callers, and keep weighted-blossom solve time unchanged.
- Add one destination type (or one visitor), not a second certificate hierarchy.

## Done when

- [x] An allocation-counting test confirms that repeated solve and dual extraction into a reused destination perform zero heap allocations once warm.
- [x] The weighted-matching checks accept the flat form and give the same verdicts as on `Duals<C>`, including on deliberately wrong duals.
- [x] `docs/conventions.md` removes the `WeightedMatchingWorkspace::duals` allocation caveat and names the allocation-free form.

## Validation

- Run `just rust`.

## Result

Weighted matching writes its duals into a reused FlatDuals without allocating, the weighted checks read the flat form directly, and the conventions drop the allocation caveat.

Validation:

- just rust: fmt --check, clippy -D warnings, workspace tests, clustering-feature checks and rustdoc -D warnings pass
- Independent verification of graph-096 passed against snapshot W863dd0d10a2a517f
