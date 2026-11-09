+++
schema_version = 1
id = "pbqp-025"
key = "search-state"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = false
priority = "high"
slice = "exact"
blocked_by = ["pbqp-024"]
+++
# Add decisions, the search state and replay

## Outcome

Decisions, a `SearchState` with `mark`, `undo_to`, `apply`, batched `replay` and `Clone`, and a shared incumbent exist for search strategies to use.

## Context

Before starting: brief open question 6 reopened state restoration on 2026-11-09. Settle it with the user, trailing against copying plus recomputation, and update D17 before building `SearchState`.

Read D17 and D18 in `.zdev/pbqp/brief.md` and §1 and §3 of [search and state](../background/search-and-state.md). Decisions are constraints, `Assign(node, option)` and `Remove(node, option)`, never branch indices; assumptions are decisions applied at the root, and a decision's removals carry the decision reason. Paths never record eliminations. Replay applies all decisions and then runs propagation once, so it may legitimately reach a state incomparable with the one incremental search reached; only determinism and soundness are required. The incumbent is a shared object (an atomic cost with `fetch_min` and a locked assignment, D12) even in a sequential solve.

## Boundaries

- Do not build a search strategy, the path-prefix store or the open-node record; D17 builds the latter two with their first consumer in S3 or S5.

## Done when

- [ ] Replaying the same path twice with the same UB gives identical states.
- [ ] A replayed state is sound: it keeps every assignment consistent with the path that costs less than UB (checked by brute force), and its certificate passes the independent check.
- [ ] `undo_to` after applying decisions restores the state exactly, and a clone is unaffected by later changes to the original.
- [ ] The incumbent keeps the lowest of concurrent offers, tested from several threads.

## Validation

- Run `just check`.
- Run `just msrv`.
