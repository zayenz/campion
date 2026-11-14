+++
schema_version = 1
id = "path-search-012"
key = "point-to-point"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add A* and bidirectional Dijkstra

## Outcome

Point-to-point shortest paths come from A* with a caller heuristic and from bidirectional Dijkstra, both checked against Dijkstra, with commands, manifests and documentation pages.

## Context

The brief's "Additions" give the ids `path-search.astar` and `path-search.bidirectional`. Weights are non-negative, as for Dijkstra. A* accepts consistent heuristics only: before searching, the solver checks consistency, h(u) ≤ w(u, v) + h(v), on every input arc in O(m), and returns a typed error on a violation, so an early stop cannot hide one. The command line has no caller heuristic, so its default is the zero heuristic, recorded in the solver's `configuration` in the run record and stated on the page, which also says that the figure then measures Dijkstra stopped at the target. The contraction hierarchy's query is already bidirectional, so its workspace is a pattern to follow. Follow `contraction-hierarchies` for `--source` and `--target` defaults and for an unreachable target giving infeasible status. `promote-point-to-point` records results and adds the registry entries.

## Done when

- [x] Both give Dijkstra's distance for sampled pairs on generated digraphs and undirected graphs, and A* does so with the zero heuristic and with consistent non-zero ones.
- [x] A hand-made graph with an inconsistent heuristic, one arc where h(u) > w(u, v) + h(v), gives the typed error.
- [x] A violation on an arc the search would never relax (s→t weight 10, s→a 1, a→t 1, heuristics s 0, a 100, t 0) still gives the typed error.
- [x] The returned path is a real path of the reported length, and an unreachable target gives an infeasible outcome.
- [x] Each workspace repeats a query without allocating, shown by a test with a counting allocator.
- [x] A property test shows that permuting the edges leaves the distance unchanged.
- [x] Both are reached from `campion path-search` on a `p sp` file, A*'s run record names the zero heuristic in its configuration, and `benchmarks/path-search-astar.toml`, `benchmarks/path-search-bidirectional.toml` and a documentation page for each exist.

## Validation

- Run `just rust`.
- Run `just bench` on both new manifests; a dirty-checkout warning is expected here, and the recorded runs belong to `promote-point-to-point`.

## Result

A* with a caller heuristic (consistency checked on every arc before searching, typed error on violation) and bidirectional Dijkstra give point-to-point shortest paths checked against Dijkstra, with allocation-free repeated queries, campion path-search commands, benchmark manifests and documentation pages.

Validation:

- just rust passed
- just bench on benchmarks/path-search-astar.toml and benchmarks/path-search-bidirectional.toml passed
- git diff --check passed after the documentation repair
