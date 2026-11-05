+++
schema_version = 1
id = "path-search-002"
key = "bellman-ford"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-001"]
+++
# Add Bellman-Ford

## Outcome

Single-source shortest paths accept negative weights, returning distances and potentials, or a negative cycle as a witness.

## Context

See "Shortest paths" in [algorithm-catalogue.md](../../graph/background/algorithm-catalogue.md). A negative cycle reachable from the source is an outcome with a witness, not an error. It gives infeasible status. Follow the path the `dijkstra` task set: adapter, command, a manifest of its own and a documentation page. `promote-paths` records results and adds the registry entry. A recorded sum of distances is checked, as in `dijkstra`.

## Done when

- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] The result agrees with Dijkstra on non-negative generated graphs, which is the cross-check, and with the oracle on small graphs with negative weights.
- [ ] A negative cycle witness is a real cycle of negative total weight, checked from the input.
- [ ] Weights that could overflow give an error.
- [ ] `campion path-search shortest-paths --algorithm bellman-ford` works, and a manifest and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.
