+++
schema_version = 1
id = "pbqp-104"
key = "proof-removals"
area = "pbqp"
status = "done"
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

- [x] VeriPB accepts every proof of the proof manifest within `just proof-check`'s 600 s timeout, including CELAR6-SUB0 dfs-bab.
- [x] The tier-1 and tier-2 proof tests still pass, and a mutated removal step is rejected.
- [x] The task result reports, per instance, proof size and VeriPB check time before and after.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

DFS proofs keep every D clean by folding cancellation moves (dead-row at_most marginals, EO at_most for decision siblings, reason clauses) into each D pol, so removals, bound fails, wipeouts and closes become hinted RUPs. VeriPB accepts all 18 proof-manifest proofs within 600 s; CELAR6-SUB0 dfs-bab went from 5,499 s to 108 s (104.5 to 141.1 MB), wdeg-edac from 147 s to 65 s. Search and node counts are unchanged.

Validation:

- just check passed; just veripb passed (10 tests, including insufficient-hint and mutated-removal rejection); just proof-check: 18 accepted, 0 rejected, 0 timeouts; node counts identical to a 33a6bf5 baseline; independent Codex verification PASS, with VeriPB accepting a regenerated CELAR6 dfs-bab proof in 119 s and rejecting cancellation and hint mutations
