+++
schema_version = 1
id = "path-search-001"
key = "dijkstra"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["graph-010", "graph-008", "graph-006"]
+++
# Add campion-path-search with Dijkstra

## Outcome

A new family crate gives single-source shortest paths by Dijkstra, with a path tree, potentials as a certificate, an independent checker, `campion path-search shortest-paths`, a manifest and a documentation page.

## Context

This is the crate's tracer, so read the [brief](../brief.md) and the `graph` [brief](../../graph/brief.md), then copy how `campion-graph` reached its command and manifest in its `kruskal` task. Read "Shortest paths" in [algorithm-catalogue.md](../../graph/background/algorithm-catalogue.md). Use the 4-ary heap from `campion-graph`, with lazy deletion, and a reusable workspace. Weights are non-negative, and a negative weight is an error. The file format is DIMACS `p sp` through `campion-graph`'s reader. The registry test derives a crate from `family`, so `path-search` needs its hyphen mapped to `_` in `crates/campion/tests/registry.rs`. The facade gains `campion::path_search`. Its oracle sits at `campion_path_search::brute_force`, with an adapter and an experimental registry entry `path-search.brute_force`, as in `campion-graph`. The solver is `path-search.dijkstra`, and its `Assignment` is a distance per node. The recorded cost is the sum of finite distances. `--source` defaults to the first node.

## Done when

- [x] Dijkstra agrees with a brute-force oracle over simple paths on small generated digraphs, and on undirected graphs.
- [x] A checker confirms distances from the input alone, through feasible potentials and tight tree arcs, and rejects tampered distances and parents.
- [x] Unreachable nodes have infinite distance, a negative weight gives an error, and weights that could overflow give an error, including the recorded sum of distances.
- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [x] The workspace repeats a solve without allocating, shown by a test with a counting allocator.
- [x] `campion path-search shortest-paths` works on a `p sp` file, and `benchmarks/path-search-dijkstra.toml` meets the `graph` brief's rule for manifests and runs through `campion-bench`.
- [x] `docs/algorithms/` has a page, `campion::path_search` reaches it with the feature on, and the facade keeps it out of the defaults until promotion.
- [x] `crates/campion-path-search/Cargo.toml` has `publish = false`, which `promote-paths` removes.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.

## Result

Added campion-path-search with Dijkstra on the 4-ary heap, a workspace that stops allocating once warm, an independent checker, a simple-path oracle, campion path-search shortest-paths, a manifest, a page and the facade feature.

Validation:

- just rust passed
- just check passed
- just msrv passed
- cargo check -p campion-path-search passed
- just bench benchmarks/path-search-dijkstra.toml ran with no contradiction (dirty, not recorded)
- zdev check path-search passed
- git diff --check passed
- independent verification: plan, then full review passed
