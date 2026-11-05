+++
schema_version = 1
id = "path-search-004"
key = "all-pairs"
area = "path-search"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-002"]
+++
# Add all-pairs shortest paths

## Outcome

All-pairs distances come from Floyd-Warshall for dense graphs and Johnson for sparse ones, with negative weights allowed and a negative cycle reported as a witness.

## Context

Results are a row-major `n × n` slice. Johnson reweights with Bellman-Ford potentials and runs Dijkstra from each node, reusing one workspace. Floyd-Warshall returns next-hop data, so that paths can be rebuilt. Because the output is quadratic, check the size on entry and return an error when `n²` will not fit. Follow the path the `dijkstra` task set: adapter, command, a manifest of its own and a documentation page. `promote-paths` records results and adds the registry entry. A recorded sum of distances is checked, as in `dijkstra`.

## Done when

- [ ] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [ ] Floyd-Warshall and Johnson agree with the brute-force oracle on small generated graphs with negative weights, with each other, and with repeated Bellman-Ford.
- [ ] A negative cycle gives a library result carrying a real cycle, and an infeasible outcome in the run record. Weights that could overflow give an error.
- [ ] A path rebuilt from the next-hop data has the reported distance.
- [ ] `campion path-search all-pairs` works with both algorithms, and manifests and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifests; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.
