+++
schema_version = 1
id = "path-search-004"
key = "all-pairs"
area = "path-search"
status = "done"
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

- [x] A property test shows that permuting the input edges leaves the optimal value unchanged.
- [x] Floyd-Warshall and Johnson agree with the brute-force oracle on small generated graphs with negative weights, with each other, and with repeated Bellman-Ford.
- [x] A negative cycle gives a library result carrying a real cycle, and an infeasible outcome in the run record. Weights that could overflow give an error.
- [x] A path rebuilt from the next-hop data has the reported distance.
- [x] `campion path-search all-pairs` works with both algorithms, and manifests and documentation exist.

## Validation

- Run `just rust`.
- Run `just bench` on the new manifests; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-paths`.

## Result

Added Floyd-Warshall and Johnson over a shared all_pairs Instance with row-major distance and parent matrices, rebuildable paths, a size check on entry and a checked negative-cycle witness. Both check every row before returning; f64 rounding that breaks a result is an error. Includes adapters, campion path-search all-pairs, a manifest and a page for each algorithm.

Validation:

- just rust passed
- just bench benchmarks/path-search-floyd-warshall.toml and benchmarks/path-search-johnson.toml ran with no contradiction (dirty, not recorded)
- just check passed
- just msrv passed
- zdev check path-search passed
- git diff --check passed
- independent verification: full review found one low doc issue, coordinator corrected it, focused recheck passed
