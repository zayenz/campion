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

On 2026-11-09 D12 adopted lessons from Gecode's portfolio work; read [portfolio lessons](../background/portfolio-lessons.md) §1. The incumbent is versioned: each accepted change increments an epoch, so workers adopt a new incumbent at safe points and shared items can name the epoch they depend on. Its assignment is cheap to read, without copying, for solution-guided value ordering (pbqp-026 prefers the incumbent's option) and as the LNS source. Search prunes only with bounds read from the incumbent; this task documents that contract on the type, and pbqp-026 obeys it. Validating an offer's cost against the original instance belongs to the PBQP layer, which keeps this type free of PBQP types.

## Boundaries

- No search strategy and no work pool; DFS uses this in pbqp-026 and parallel search in S3.

## Done when

- [ ] Concurrent offers from several threads leave the lowest offered cost, and the stored assignment is the one offered with that cost, for i64 and f64 costs.
- [ ] The first offer on an empty incumbent is accepted, and a higher-cost offer changes nothing. In deterministic mode an equal-cost offer replaces the assignment exactly when it is lexicographically smaller, without changing the stored cost; an identical or larger one changes nothing. Tests offer equal-cost assignments in both orders and concurrently, for i64 and f64.
- [ ] Each accepted offer, including an equal-cost lexicographic replacement, increments the incumbent's epoch exactly once; a rejected offer leaves it unchanged. A reader gets the cost, the assignment and the epoch of one accepted offer together, never a mix of two, and reading the assignment does not copy it. Tests check this under concurrent offers.
- [ ] The type's documentation states the pruning contract: search prunes only with bounds read from the incumbent and offers each solution before using its cost as a bound, so an exhausted search proves the incumbent optimal.
- [ ] The incumbent is `Send` and `Sync`, checked at compile time.

## Validation

- Run `just check`.
- Run `just msrv`.
