+++
schema_version = 1
id = "path-search-010"
key = "min-ratio-cycle"
area = "path-search"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["path-search-009"]
+++
# Add the minimum ratio cycle

## Outcome

A cycle of least total weight over total transit time comes from Howard's policy iteration, with the same kind of certificate. It is reached as `campion path-search min-ratio-cycle`, with a manifest and a documentation page.

## Context

This extends `min-mean-cycle`, whose mean is the ratio with every transit time one. Transit times are non-negative integers, and every cycle must have positive total transit time: if a cycle of zero total transit time exists, the solver returns a typed error. An acyclic digraph gives the no-cycle outcome, as for the mean. Karp's algorithm covers unit transit times only, so the oracle enumerates simple cycles of small digraphs, in `campion_path_search::brute_force`. The certificate is a cycle of ratio p/q and potentials for the weights q·w − p·t. A `p sp` file carries one weight per arc, so the command needs a file form with a transit time per arc. `campion-path-search` owns it: an Iris spec in `crates/campion-path-search/formats/` and a hand-written writer, following `campion-graph`'s DIMACS forms, documented in the module and on the page. Record the cost as `min-mean-cycle` does: the exact ratio in the library result, rounded half-to-even to six digits in the run record, with known values from the oracle rounded the same way.

## Boundaries

- Directed graphs only, as for the minimum mean cycle.

## Done when

- [x] The ratio equals the oracle's on small generated digraphs, and equals the minimum mean when every transit time is one.
- [x] The certificate check accepts every result and rejects tampered cycles and potentials.
- [x] A digraph with a cycle of zero total transit time gives the typed error, an acyclic digraph gives the no-cycle outcome, and an ordinary digraph gives the optimal ratio; weights or times that could overflow once scaled give an error.
- [x] Writing then reading a generated instance in the new file form gives the same instance, and malformed lines give read errors with their line numbers.
- [x] A property test shows that permuting the arcs leaves the ratio unchanged.
- [x] `campion path-search min-ratio-cycle` works on a file in the new form, and `benchmarks/path-search-min-ratio-cycle.toml` and `docs/algorithms/path-search-min-ratio-cycle.md` exist.

## Validation

- Run `just rust`.
- Run `just bench benchmarks/path-search-min-ratio-cycle.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-cycles`.

## Result

Added the minimum cost-to-time ratio cycle through a shared Howard engine, with a simple-cycle oracle, certificate checks, typed zero-time and infeasible outcomes, an Iris file form, the min-ratio-cycle CLI command, a benchmark manifest and an algorithm page.

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, rustdoc)
- just bench benchmarks/path-search-min-ratio-cycle.toml solved all 3 entries optimally with no contradictions
- cargo check -p campion-path-search with and without --features formats is clean
- Independent read-only verification passed every done-when item, including naming and decomposition
