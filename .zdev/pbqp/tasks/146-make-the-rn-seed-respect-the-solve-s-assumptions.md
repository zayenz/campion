+++
schema_version = 1
id = "pbqp-146"
key = "seed-under-assumptions"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
blocked_by = []
+++
# Make the RN seed respect the solve's assumptions

## Outcome

A solve with assumptions starts from an RN solution that satisfies them whenever RN finds one, so forbidding or fixing options no longer costs the search its initial upper bound.

## Context

`seed_upper_bound` in `crates/campion-pbqp/src/exact.rs` runs `heuristic::run` on the instance without the assumptions, and `Offer` drops the solution when it breaks one. pbqp-094 measured the effect ([reuse-across-edits.md](../background/reuse-across-edits.md) §3): forbidding the optimum's option by an assumption took 2.06 [1.11, 3.05] times as long as rebuilding the instance and solving it cold on 39 of 46 edits, and the other 7 reached the 1,000-node limit; the median was 12 search nodes against 1. The local-search seed starts from the same RN assignment. Brief D7 offers assumptions as the way to solve a changed instance again, and LNS and fusion use them with a warm start. The harness, instances and raw records are in `~/projects/campion-evidence/campion/pbqp-094/`.

## Boundaries

- Solves without assumptions keep their status, cost, bound and node counts, and a solve with a warm start still skips the seed.
- The standalone heuristic solvers and their results do not change.
- RN run under assumptions may report optimality or infeasibility only for the instance under those assumptions; nothing may read it as a statement about the whole instance.

## Done when

- [x] The RN seed, and the local search that starts from it, run on the domains that the assumptions leave, and a focused test shows that the seed is offered where it was dropped before.
- [x] Property tests with random fixed and forbidden options, infeasible ones and contradictory ones included, agree with brute force for each exact configuration that seeds with RN, on one thread and on more.
- [x] The pbqp-094 edits that forbid the optimum's option are solved again, and the task result gives assumed against rebuilt time and node counts before and after.
- [x] The documentation of the seed and of assumptions says what the seed does with them.

## Validation

- Run `just check`.
- Keep each measuring script to about a minute.

## Result

RN and the local-search seed run on the options that the assumptions leave. On the 46 pbqp-094 edits that forbid the optimum's option, the assumed solve takes as many search nodes as the rebuilt instance on every edit, none hits the 1,000-node limit (7 did), and the median time against a rebuild fell from 1.77 to 0.94 on the 39 edits solved before (CPU time, measured under load). Results without assumptions are unchanged.

Validation:

- Property tests against brute force over every seeding configuration and the portfolio, on 1 and 3 threads: passed
- Status, bound, solution and node counts without assumptions equal the base on 30 pbqp-094 graphs
- just check: passed; focused tests, Clippy and docs passed again after a rename
- just veripb: 30 passed
- Independent review: PASS, no required corrections; two of three optional suggestions applied
