+++
schema_version = 1
id = "graph-022"
key = "perfect-matching"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-021"]
+++
# Add minimum weight perfect matching

## Outcome

Callers get a minimum weight perfect matching, or an infeasible outcome with a witness when none exists.

## Context

See "Variants and reductions" in [matching.md](../background/matching.md). This is a wrapper that transforms weights and calls the weighted blossom in maximum cardinality mode. The Gallai-Edmonds witness from the cardinality matching serves as proof of infeasibility, so a missing perfect matching is reported as an outcome and not an error. Blossom V's undefined behaviour here is the warning.

## Done when

- [ ] The result agrees with a brute-force oracle on small generated graphs with an even number of nodes.
- [ ] A graph with no perfect matching gives an infeasible outcome, with a witness that a test checks.
- [ ] The transformed weights cannot overflow unnoticed.
- [ ] The command gains a `--perfect` option, a mode of `graph.weighted_blossom` with no solver id or manifest of its own, and the matching documentation covers it.

## Validation

- Run `just rust`.
