+++
schema_version = 1
id = "pbqp-034"
key = "shared-incumbent"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "exact"
blocked_by = []
+++
# Add the shared incumbent

## Outcome

A shared incumbent holds the best known cost and its assignment, keeps the lowest of concurrent offers, and is used even in a sequential solve.

## Context

D12 and D19 in `.zdev/pbqp/brief.md` require the incumbent to be a shared object even in a sequential solve: an atomic cost with `fetch_min` semantics and a locked assignment. D18 requires incumbent ties to break by (cost, lexicographic assignment) in deterministic mode, so the kept assignment never depends on arrival order. D17 lists the incumbent among the search infrastructure that stays free of PBQP types, in `campion-pbqp::search`. It was split out of pbqp-025 so restoration and concurrency are verified separately. Incumbent comparisons use exact costs; the f64 pruning tolerance of open question 8 belongs at bound comparisons, not here.

## Boundaries

- No search strategy and no work pool; DFS uses this in pbqp-026 and parallel search in S3.

## Done when

- [ ] Concurrent offers from several threads leave the lowest offered cost, and the stored assignment is the one offered with that cost, for i64 and f64 costs.
- [ ] The first offer on an empty incumbent is accepted, and a higher-cost offer changes nothing. In deterministic mode an equal-cost offer replaces the assignment exactly when it is lexicographically smaller, without changing the stored cost; an identical or larger one changes nothing. Tests offer equal-cost assignments in both orders and concurrently, for i64 and f64.
- [ ] The incumbent is `Send` and `Sync`, checked at compile time.

## Validation

- Run `just check`.
- Run `just msrv`.
