+++
schema_version = 1
id = "network-028"
key = "closeness-betweenness-checks"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["network-026"]
+++
# Check closeness and betweenness by an explicit slower recomputation

## Outcome

Closeness and betweenness results each have a check method on `distance::Instance` that recomputes them by an independent, slower route and compares, documented as a recomputation rather than a certificate.

## Context

`docs/conventions.md` lists `ClosenessWorkspace` and `BetweennessWorkspace` as gaps with no check. Unlike diameter, eccentricity or PageRank, their results have no small certificate: the final aggregates do not certify every distance and every shortest-path count (decided 2026-12-12 after the external review). Retaining every source's predecessor DAG in a warmed workspace to make them checkable would cost O(n·m) memory and break the workspaces' allocation-free contract, so do not do that.

Instead give each a check that recomputes from the instance by a route that shares no code with the solve beyond the input types:

- Closeness (`crates/campion-network/src/closeness.rs`): exact `Ratio` values and `distance_total` are compared exactly against all-pairs distances computed independently, for example by `brute_force::DistanceMatrix::of` (Floyd-Warshall, `brute_force.rs:225-240`) and its `closeness`/`harmonic_closeness`; the f64 harmonic values within the module's stated rounding.
- Betweenness (`crates/campion-network/src/betweenness.rs`): node and edge values compared, within the module's rounding bound, against counts recomputed from an all-pairs distance matrix with checked path counts. `brute_force::betweenness` enumerates simple paths and only suits tiny graphs, so it stays the test oracle, not the check.

These checks are O(n^3) time and O(n^2) memory; document the cost and that they are meant for small and medium graphs and tests. Path-count overflow in the check is its own error, distinct from a mismatch. The check method naming follows what network-026 settles for `distance::Instance`.

## Boundaries

- Do not change the solves or make their workspaces keep predecessor DAGs.
- Do not call the Brandes or closeness solve from the check.

## Done when

- [ ] `distance::Instance` has check methods for closeness and betweenness results that recompute independently, with documentation stating cost and that a pass means agreement with a recomputation.
- [ ] Tests show valid results pass on graphs with loops, parallel edges, weights and digraphs, and that a tampered value fails.
- [ ] The `docs/conventions.md` workspace table names both checks as recomputations.

## Validation

- cargo test -p campion-network --locked
- just rust
