+++
schema_version = 1
id = "path-search-003"
key = "dag-paths"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-002", "graph-024"]
+++
# Add shortest and longest paths in DAGs

## Outcome

Callers get shortest and longest paths in a DAG in linear time, and a graph with a cycle is refused with the cycle as witness.

## Context

Use topological order from `campion-graph`. Longest path here means the DAG case. The [brief](../brief.md) rules out general longest simple paths, and says an unreachable node is `None` in a longest-path result. Follow the path the `dijkstra` task set: adapter, command, a manifest of its own and a documentation page. `promote-paths` records results and adds the registry entry. A recorded sum of distances is checked, as in `dijkstra`.

## Done when

- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [x] Shortest paths agree with Bellman-Ford on generated DAGs, and longest paths agree with Bellman-Ford on negated weights, which is the cross-check.
- [x] Results agree with a brute-force oracle on small DAGs, with negative weights.
- [x] A cyclic input gives an error carrying a real cycle.
- [x] An unreachable node is `None` in a longest-path result, and weights that could overflow give an error.
- [x] `campion path-search dag-paths --longest` works, and a manifest and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.

## Result

Added dag_paths with shortest and longest paths in O(n + m) through campion-graph's topological order. A cycle of finite edges is refused with a checked witness. A longest-path result has None for an unreachable node and is checked by reduction to negated weights. Includes a relabelled rooted_dag bench source, a manifest, a page and campion path-search dag-paths.

Validation:

- just rust passed
- just bench benchmarks/path-search-dag-paths.toml ran with no contradiction (dirty, not recorded)
- just check passed
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review found two low doc issues, coordinator corrected them, focused recheck passed
