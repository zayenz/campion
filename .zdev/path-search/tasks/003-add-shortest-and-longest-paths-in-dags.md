+++
schema_version = 1
id = "path-search-003"
key = "dag-paths"
area = "path-search"
status = "open"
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

- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] Shortest paths agree with Bellman-Ford on generated DAGs, and longest paths agree with Bellman-Ford on negated weights, which is the cross-check.
- [ ] Results agree with a brute-force oracle on small DAGs, with negative weights.
- [ ] A cyclic input gives an error carrying a real cycle.
- [ ] An unreachable node is `None` in a longest-path result, and weights that could overflow give an error.
- [ ] `campion path-search dag-paths --longest` works, and a manifest and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.
