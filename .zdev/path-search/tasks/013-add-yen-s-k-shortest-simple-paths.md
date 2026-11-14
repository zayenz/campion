+++
schema_version = 1
id = "path-search-013"
key = "yen"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add Yen's k shortest simple paths

## Outcome

The k shortest simple paths between two nodes come from Yen's algorithm over banned-edge masks, checked against brute-force path enumeration, with a command, a manifest and a documentation page.

## Context

The brief's "Additions" give the id `path-search.yen`. Ban edges and nodes between spur searches with `campion_graph::Mask` rather than copying the graph. Dijkstra takes no mask today; `dag_paths.rs` shows how this crate uses one. Weights are non-negative. Paths of equal length need a deterministic, documented order (the `graph` brief's "Ties"). The oracle enumerates simple paths, as `campion_path_search::brute_force` already does for distances. A manifest has no solver parameters, so the command needs a default k. The recorded cost is a summary, such as the sum of the k lengths, checked for overflow (the `graph` brief's "Recorded cost"). Fewer than k simple paths is a normal result, and no path at all gives infeasible status.

## Done when

- [x] The k paths equal the oracle's k shortest, in the documented order, on small generated graphs and digraphs.
- [x] A test checks from the input that every path is simple, runs from source to target and has its reported length, and that no path repeats.
- [x] A target with no path gives an infeasible outcome, and one with fewer than k paths gives them all.
- [x] A property test shows that permuting the edges leaves the k lengths unchanged.
- [x] The command works on a `p sp` file, and `benchmarks/path-search-yen.toml` and `docs/algorithms/path-search-yen.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/path-search-yen.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-point-to-point`.

## Result

Yen's k shortest simple paths (path-search.yen) bans edges and nodes with campion_graph::Mask between spur searches, orders ties by length, edge count and edge ids, and records the overflow-checked sum of path lengths; it is checked against brute-force simple-path enumeration and ships with the path-search yen command, a manifest and a documentation page.

Validation:

- just rust passed: fmt check, clippy -D warnings, all workspace tests including the Yen oracle, simplicity and permutation tests, and rustdoc -D warnings
- just bench benchmarks/path-search-yen.toml: all three instances optimal with no contradictions
