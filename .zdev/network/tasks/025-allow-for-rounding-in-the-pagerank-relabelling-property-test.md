+++
schema_version = 1
id = "network-025"
key = "pagerank-relabel-rounding"
area = "network"
status = "open"
complexity = "routine"
afk = true
priority = "high"
blocked_by = ["network-012"]
+++
# Allow for rounding in the PageRank relabelling property test

## Outcome

`relabelling_nodes_permutes_the_scores_within_the_error_bounds` in `crates/campion-network/tests/pagerank.rs` passes on every input, so `just rust` no longer fails at random.

## Context

The test asserts that two solves of relabelled graphs lie within the sum of their reported error bounds, with no allowance for rounding. The bound r/(1−α) holds in exact arithmetic, and `pagerank::check` already allows for the rounding of both computations; the other oracle tests in the same file add `ORACLE_ERROR`. Proptest found a failing case, which it shrank to `(nodes, pairs) = (3, [(2, 2), (2, 2), (0, 2), (1, 2)]), salt = 6110229425430070300` (seed line `cc 5d95250bacb0c7e6d1316ef9dbbb9082c6eac1034a87813db0d8a0aefe56d730`). It blocked validation for flow-011 in an unrelated crate. Found while verifying structure-016 and flow-011 on 2026-11-21.

## Boundaries

- Change the test, not the solver, unless the failing case shows that the reported bound misses more than rounding; in that case report it instead of widening the test.
- Keep the assertion meaningful: allow only a rounding-sized slack.

## Done when

- [ ] The test adds a rounding allowance in line with the file's other float comparisons, and the comment states why.
- [ ] `crates/campion-network/tests/pagerank.proptest-regressions` holds the failing case's seed and is tracked, as the repository's other proptest regression files are, and the test passes on it.
- [ ] The failing case's distance and bounds were inspected, and the excess over the summed bounds is rounding-sized.

## Validation

- `cargo test -p campion-network --test pagerank`
- `just rust`
