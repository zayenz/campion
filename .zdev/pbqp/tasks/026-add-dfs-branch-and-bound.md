+++
schema_version = 1
id = "pbqp-026"
key = "dfs-bab"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["pbqp-025", "pbqp-010", "pbqp-011", "pbqp-012", "pbqp-034"]
+++
# Add DFS branch and bound

## Outcome

An exact solve runs DFS branch and bound on the search state and returns a PBQP result holding the core `Report` and the root certificate, reporting each improving solution and bound as it goes.

## Context

Read D5, D7, D9, D17 and D19 in `.zdev/pbqp/brief.md`. The heuristic solver or a warm-start solution seeds UB. Branching supports d-way (assign each option) and binary (assign, then remove) modes. Value order prefers the incumbent's option, then the lowest reparametrised unary cost; variable orderings are plug-ins and include the RN selection rules. Each node runs the engine under its stopping policy; at a leaf, backpropagation completes the assignment and the checker confirms it. Assumptions are root decisions. Limits are `campion_core::Limits`; the discrepancy limit waits for S4 (D7). Branching, improving solutions and bounds emit search events through the observer (D19), statically dispatched. The result type wraps `campion_core::Report` and adds the root certificate for i64 solves (D9).

Pruning follows D12's offer-before-prune rule ([portfolio lessons](../background/portfolio-lessons.md) §1): the search offers each solution to the shared incumbent, with its cost from the checker rather than c₀, and prunes only with bounds read back from the incumbent, adopting a changed incumbent by its epoch. The value order reads the incumbent's assignment without copying it.

## Boundaries

- Sequential DFS only; no LDS, HBFS or parallel search.

## Done when

- [ ] On instances of every generator within the brute-force limit, the exact solve's optimum equals brute force, the checker accepts the solution, and infeasible instances report `Infeasible`.
- [ ] Under node or time limits the report is `Feasible` or `Unknown` with a lower bound that does not exceed the brute-force optimum.
- [ ] Both branching modes and at least two variable orderings reach the same optimum.
- [ ] Assumptions restrict the solution as given, and a warm start that is already optimal finishes `Optimal` without improving solutions.
- [ ] A test observer sees branching events, improving solutions in strictly decreasing cost and lower bounds in non-decreasing order.
- [ ] The root certificate of an i64 solve passes the independent check.
- [ ] An `Optimal` result rests only on bounds read from the incumbent: a test in which a solution is offered to the incumbent from outside the search during the solve (as another worker would) still ends with the brute-force optimum, and the reported solution is the incumbent's.

## Validation

- Run `just check`.
- Run `just msrv`.
