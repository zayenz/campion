+++
schema_version = 1
id = "path-search-009"
key = "min-mean-cycle"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add the minimum mean cycle

## Outcome

A minimum mean cycle of a weighted `Digraph` comes from Howard's policy iteration, with the cycle and potentials as a certificate. It is reached as `campion path-search min-mean-cycle`, with a manifest and a documentation page.

## Context

Read "Additions (2026-11-11)" in the [brief](../brief.md) and section 4 of [roadmap-2026-11.md](../../_notes/roadmap-2026-11.md). Karp's O(nm) algorithm is the oracle, so it sits with the crate's other oracles in `campion_path_search::brute_force`. The mean of the returned cycle is rational, p/q for weight p over q arcs, so the certificate stays integral: potentials under which every arc has non-negative reduced weight for the weights q·w − p. The brief asks for that check through the existing Bellman-Ford checker. `single_source::Instance::check_shortest_paths` takes a distance and a parent per node from a source, so run it on the scaled weights with a virtual source, or add a plain potentials check beside it if that is simpler and as independent. Scaling multiplies weights by up to n, so extend the range rule ("Range" in `single_source.rs`) to the scaled weights and refuse input that could overflow.

The library result keeps the exact rational. The run record cannot: the adapter's `digits` is 6, and the recorded cost is the value rounded half-to-even to six decimal digits, that is round(value × 10⁶) as an `i64`; a value whose scaled form does not fit is an adapter error. Manifest known values come from Karp's oracle rounded the same way. State this on the page and in the manifest header. An acyclic digraph has no cycle and gives infeasible status, with a topological order as witness. Follow the path the `bellman-ford` task set: adapter, command, `benchmarks/path-search-min-mean-cycle.toml` and `docs/algorithms/path-search-min-mean-cycle.md`. `promote-cycles` records results and adds the registry entry.

## Boundaries

- Directed graphs only: on an undirected graph an edge there and back is already a cycle, so the problem reduces to the lightest edge.

## Done when

- [x] Howard's mean equals Karp's on generated digraphs with negative weights, self-loops, parallel arcs and several strongly connected components.
- [x] The certificate check accepts every result, and rejects a cycle that is not closed or has another mean, and tampered potentials.
- [x] An acyclic digraph gives an infeasible outcome with a witness that a test checks, and weights that could overflow once scaled give an error.
- [x] A property test shows that permuting the arcs leaves the mean unchanged.
- [x] The adapter records the mean rounded half-to-even to six decimal digits with `digits` 6, and a test covers means that lie exactly halfway: a cycle of 128 arcs and weight 1 has mean 1/128, recorded as 7812, and weight 3 gives 3/128, recorded as 23438.
- [x] `campion path-search min-mean-cycle` works on a `p sp` file, and the manifest meets the `graph` brief's rule for manifests and runs through `campion-bench`. The documentation page exists.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/path-search-min-mean-cycle.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-cycles`.

## Result

Add the minimum mean cycle solver: Howard policy iteration per strongly connected component, checked against Karp's oracle, with an exact rational certificate checker, combined potentials, acyclic infeasibility, overflow range rule, the campion path-search min-mean-cycle command, a benchmark manifest and the documentation page.

Validation:

- just rust exits 0 (fmt, clippy -D warnings, workspace tests, doctests, rustdoc -D warnings)
- just bench benchmarks/path-search-min-mean-cycle.toml exits 0 with no contradictions
- git diff --check is clean
