+++
schema_version = 1
id = "graph-091"
key = "dm-workspace"
area = "graph"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Decompose under a view without allocating

## Outcome

A Dulmage-Mendelsohn workspace takes a graph, sides, a view and a maximum matching of what the view shows, and reports each visible node's part and block and each visible edge's membership in some maximum matching, with no allocation per call once warm.

## Context

vallmo's CP solver will propagate all-different and the last step of global cardinality to domain consistency by removing every value edge that lies in no maximum matching (Régin's filter), and will explain a removal by the block of the removed edge. It calls this on every propagation, with the variable-value graph built once and values hidden through a `View` as domains shrink, and the matching kept current by `MatchingWorkspace::repair` (`crates/campion-graph/src/matching/hopcroft_karp.rs:127`). Today `decompose_from` (`crates/campion-graph/src/dulmage_mendelsohn.rs:151`) takes no view, returns owned `Vec`s, and builds a new `Digraph` and runs the allocating `strongly_connected_components` on every call (`square_blocks`, around line 251). Follow the shape of `MatchingWorkspace` and `SccWorkspace` (`crates/campion-graph/src/scc.rs:219`): owned buffers, a solve that takes the view, borrowed accessors for the last result, the existing free functions as wrappers. The mates use the representation `MatchingWorkspace::mates` returns, so a caller passes them straight through. Whether the blocks come from an inline Tarjan over the matching-oriented edges or from `SccWorkspace` is the implementer's choice, as long as nothing allocates once warm. This is a building block with no command or registry entry of its own ("Maturity" in the brief).

## Boundaries

- Keep the results of `decompose` and `decompose_from` unchanged.
- Do not turn edges into domain removals or add any other constraint-propagation rule; that belongs to vallmo (Campion ADR 0011).

## Done when

- [x] Once warm, repeated calls under changing views allocate nothing, shown by a test with a counting allocator.
- [x] On small generated bipartite graphs with random views, the parts, blocks and per-edge membership equal what `decompose_from` gives on the visible subgraph built explicitly, and do not depend on which maximum matching is supplied.
- [x] Hidden nodes and edges have no part, block or membership, and a matching that is not maximum on the view is refused with the existing `NotMaximum` error.
- [x] A property test shows that permuting the input edges leaves membership and the partition into blocks unchanged.

## Validation

- Run `just rust`.

## Result

DecompositionWorkspace::decompose_in decomposes a matched bipartite graph under a View with borrowed results and an inline Tarjan block search, allocating nothing once warm; decompose_from and decompose are wrappers with unchanged results.

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests including 12 Dulmage-Mendelsohn tests and 2 allocation tests, feature-gated clippy and tests, rustdoc -D warnings
- Independent verification against snapshot Wf946838984f7ce60 passed with no findings
