+++
schema_version = 1
id = "path-search-002"
key = "bellman-ford"
area = "path-search"
status = "done"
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

- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [x] The result agrees with Dijkstra on non-negative generated graphs, which is the cross-check, and with the oracle on small graphs with negative weights.
- [x] A negative cycle witness is a real cycle of negative total weight, checked from the input.
- [x] Weights that could overflow give an error.
- [x] `campion path-search shortest-paths --algorithm bellman-ford` works, and a manifest and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifest; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.

## Result

Added Bellman-Ford over a shared single_source Instance and checker. A reachable negative cycle is an infeasible outcome with a witness checked from the input. Results are checked before return, and f64 rounding that breaks them is a Rounding error. Includes overflow rules, a manifest with negative weights, a page, and --algorithm bellman-ford.

Validation:

- just rust passed
- just bench benchmarks/path-search-bellman-ford.toml ran with no contradiction (dirty, not recorded)
- just check passed
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review found three issues, corrected once, focused recheck passed
