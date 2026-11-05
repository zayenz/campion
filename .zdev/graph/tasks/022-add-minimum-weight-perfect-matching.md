+++
schema_version = 1
id = "graph-022"
key = "perfect-matching"
area = "graph"
status = "done"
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

- [x] The result agrees with a brute-force oracle on small generated graphs with an even number of nodes.
- [x] A graph with no perfect matching gives an infeasible outcome, with a witness that a test checks.
- [x] The transformed weights cannot overflow unnoticed.
- [x] The command gains a `--perfect` option, a mode of `graph.weighted_blossom` with no solver id or manifest of its own, and the matching documentation covers it.

## Validation

- Run `just rust`.

## Result

Added minimum_weight_perfect_matching with an Optimal or Infeasible outcome, the barrier as witness, checks for both, a brute-force oracle, and --perfect as a mode of graph.weighted_blossom. Of the full review's three findings, the f64 completion wording was corrected and the oracle's result type became BestMatching. The request for a workspace form was overturned: the brief and task call this a wrapper and no open task calls it in a loop, so the page says each call allocates. A fresh recheck agreed. The f64 completion path has never been exercised, because no instance produced a shortfall.

Validation:

- just rust passed
- just check passed
- just msrv passed
- zdev check graph passed
- git diff --check passed
- Focused recheck passed, snapshot compare equal:true
