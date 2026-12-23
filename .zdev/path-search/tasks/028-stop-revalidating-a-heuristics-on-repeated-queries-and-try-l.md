+++
schema_version = 1
id = "path-search-028"
key = "repeat-query"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["path-search-027"]
+++
# Stop revalidating A* heuristics on repeated queries and try landmarks

## Outcome

Repeated A* queries with the same graph, weights and consistent heuristic skip the O(n + m) consistency check after the first validation, and a small Goldberg–Harrelson landmark (ALT) experiment on the road benchmark records whether landmarks beat bidirectional Dijkstra and the contraction hierarchy there.

## Context

`AStarWorkspace::query` checks every arc against the heuristic before each search (`crates/campion-path-search/src/astar.rs`, module section "The heuristic"), because checking only relaxed arcs could pass a heuristic that misleads another query. On a road graph that check is a full pass per query. Validate once and keep the graph, the weights and the validated heuristic borrowed together in one value, so a validated heuristic cannot be paired with changed weights; queries from varying sources to the heuristic's target then skip the check. For the landmark experiment (A. V. Goldberg and C. Harrelson, "Computing the shortest path: A* search meets graph theory", SODA 2005): choose a few landmarks, store distances to and from each, and for a target t use h(v) = the maximum over landmarks of d(L, t) − d(L, v) and d(v, L) − d(t, L), clamped at zero, skipping any term with an infinite distance. Each term is consistent, and so is their maximum. Filling h for a target costs O(kn) per target; measure that cost as part of the query. Use the road-benchmark task's graphs, pairs and reporting.

## Boundaries

- Keep the existing `query` signature and its per-call check for callers that do not validate first.
- Keep the landmark heuristic an experiment in a bench or example unless it beats bidirectional Dijkstra on the measured workload; promote it to public API only then.
- Keep contraction hierarchies integer-only; defer customisable hierarchies.

## Done when

- [x] A validated heuristic value borrows the graph, weights and heuristic together, and A* queries through it skip the consistency check; a test shows it refuses an inconsistent heuristic once and answers queries from several sources correctly.
- [x] The allocation tests show warm validated queries allocate nothing.
- [x] The road benchmark records validated A* and landmark A* beside the hierarchy and bidirectional Dijkstra, and the documentation states whether landmarks were kept and why.

## Validation

- Run `cargo test -p campion-path-search --locked`.
- Run `just check`.
- Run the road benchmark's measurement command for the new contenders.

## Result

Added astar::GuidedInstance and AStarWorkspace::query_guided, which check a heuristic once against fixed graph and weights and answer later queries without the O(m) check or any allocation. Landmark A* was at least 10% faster than bidirectional Dijkstra in only one of four pair classes, so landmarks stay in the road benchmark.

Validation:

- just check passed before the final rebase
- cargo test and clippy for campion-path-search passed on current main
- Independent verifier: PASS after two docs corrections; 186,783 guided queries agree with full Dijkstra
