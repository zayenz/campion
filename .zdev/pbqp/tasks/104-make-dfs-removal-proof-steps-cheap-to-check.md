+++
schema_version = 1
id = "pbqp-104"
key = "proof-removals"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = ["pbqp-053"]
+++
# Make DFS removal proof steps cheap to check

## Outcome

The DFS proof's steps for options removed by the bound check fast enough that VeriPB accepts the `pbqp.dfs_bab` proof of CELAR6-SUB0 within `just proof-check`'s 600 s timeout, with no loss of soundness and no change to search.

## Context

pbqp-053 (commit 8d20fa3) logs a removal by bound below the root as `rup ¬P ∨ ¬x` after the node's C. Its CELAR6-SUB0 dfs-bab proof is 104.5 MB: 107,949 pols, 398,915 RUPs and 55,303 deletions over 5,739 nodes. VeriPB 3.0.2 accepts it, but only after 5,499 s. In a timed prefix a RUP costs about 12 ms and a pol about 24 ms, so the RUPs are about two-thirds of the check. Their cost comes from unit propagation through the marginals, where each step propagates tens of thousands of y literals; live dense constraints are few.

Lazy D, more deletions and `obju diff` with Δ changes only (primal-and-proofs.md Q2, Keeping it small) cut only the pol share. Dropping the removal clauses is unsound, because edge projections onto live options can make the residuals of dead y entries negative, so a later C no longer propagates an earlier removal.

Candidates:
- derive each removal clause by `pol` from C and the path literals (weaken, then saturate or divide), so it needs no propagation;
- RUP hints that limit propagation;
- a leaner removal form.

The `campion-proof` writers come from clique-004, and the move journal (`SearchState::moves_since`) is available if the design needs it. VeriPB is checked on demand only (user, 2026-11-11): keep it out of `just check`, the default `cargo test` and CI. Read the [proofs slice](../slices/proofs.md).

## Boundaries

- Proof logging only: search, its node counts and solves with proofs off are unchanged.
- The D19 encoding stays. A change to it goes to the user.

## Done when

- [ ] VeriPB accepts every proof of the proof manifest within `just proof-check`'s 600 s timeout, including CELAR6-SUB0 dfs-bab.
- [ ] The tier-1 and tier-2 proof tests still pass, and a mutated removal step is rejected.
- [ ] The task result reports, per instance, proof size and VeriPB check time before and after.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.
