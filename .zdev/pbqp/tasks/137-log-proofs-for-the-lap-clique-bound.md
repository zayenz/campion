+++
schema_version = 1
id = "pbqp-137"
key = "clique-lap-proof"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "search"
blocked_by = []
+++
# Log proofs for the LAP clique bound

## Outcome

Proof mode accepts `pbqp.dfs_bab_wdeg_edac_lap`: it logs the clique slot as a `pol` over derived clique-resource at-most-one constraints and the integral LAP duals, logs each forced-pair removal and each slot failure or floor-pruned close, and VeriPB accepts the proofs on a tiny pigeonhole, a tuple-encoded case and the five compiler instances the default leaves open, or the result states which of those time out.

## Context

LAP is the best observed compiler configuration: at 60 s it proves 30 of 30 compiler instances at PAR2 0.40 s against the default's 25 of 30 at 20.06 s (measured under load). On sqlite3GenerateConstraintChecks the default ran 359,771 nodes without finishing and LAP proved it in 3,809 nodes; two of the five open cases finish at the root ([toulbar2-gap.md](../background/toulbar2-gap.md) §11). Making that result independently checkable is the priority (decided 2026-12-12 after the external review). Today proof mode refuses the slot with `ProofError::CliqueBound` (`crates/campion-pbqp/src/proof.rs`, around line 932). The root certificate (`certificate.rs`, around lines 176 and 215–301) can include clique duals, but it does not certify the closes that search makes.

Build it in three increments, in the proof feature only:

1. **At-most-one constraints.** For each chosen resource clique, derive the pair exclusions x_ia + x_jb ≤ 1 per ∞ pair. Clause-encoded pairs already supply them under D19; for tuple-encoded pairs derive them from the y marginals and the exactly-one constraints. Build each AMO_{Q,r} once per valid scope by cutting planes, along the induction of Dold, Katsirelos et al. (CP 2026). Cache derived constraints by actual option set and scope; a fact that rests on a branch decision must not survive the undo of that decision unguarded.
2. **The slot bound.** Combine the current reparametrisation with the integral row and resource duals in the established sign convention: D_slot = D + Σ u'ᵢ·EOᵢ + Σ (−v_r)·AMO_{Q,r}, with dead options cleaned by the existing `residuals.rs` cancellations (the pbqp-100 plan's proof section, option (a)). Keep the slot-raised objective C_slot and its hints in the proof frame. Check that the clique cover charges no unary cost twice. Test an overlapping candidate pair and a clique with a private spill alternative.
3. **Forced-pair prunes.** For each forced-pair removal that search actually makes, solve that restricted LAP row again in proof mode to recover a dual or infeasibility evidence; the scalar that `search/clique_slot.rs`'s `forced_prunes` (around line 426) uses is not enough, and `compute_forced_costs` gives no duals. Optimise only if this re-solve dominates. Cover slot failure, a node closed by the slot's floor and Luby restarts before claiming the configuration supported.

A search proof that times out in checking is not a checked result. VeriPB runs only through its explicit recipes. Read the [search slice](../slices/search.md).

## Boundaries

- Keep the slot's search behaviour and certificate unchanged; only proof mode changes, and logged and ordinary runs search the same nodes.
- Combinations that proof mode already refuses (VAC with RII or RM, and the slot with DEE unless the dominance deaths have a residual cancellation) may stay refused with typed errors.

## Done when

- [x] `solve_with_proof` accepts `pbqp.dfs_bab_wdeg_edac_lap` under DFS and Luby restarts, and VeriPB accepts its proofs on brute-forceable fixtures: a tiny pigeonhole clique, overlapping cliques with a shared candidate pair, a clique with a private spill alternative, and a tuple-encoded pair.
- [x] Focused proof tests cover a slot failure, a floor-pruned close and a forced-pair removal, and the logged run's node counts equal the ordinary run's.
- [x] `benchmarks/pbqp-proof.toml` or a new proof manifest includes the configuration on the five previously unproved compiler instances, and the task result states for each whether the proof-check recipe accepted it or timed out, with proof size and logged and ordinary node counts.

## Validation

- Run `just check` and `just veripb`.
- Run the proof-check recipe on the proof manifest from a clean checkout.

## Result

Proof mode accepts the LAP clique bound under DFS and Luby restarts: slot failures, floor-pruned closes and forced-pair removals are logged as steps VeriPB checks. HBFS, DEE, VAC, RII and RM together with the bound stay refused. All five compiler instances of benchmarks/pbqp-proof-lap.toml were accepted; the largest proof was 390.8 MB.

Validation:

- just check passed; after the rework, workspace clippy, docs and 1,137 pbqp and CLI tests passed
- just veripb passed, and just proof-check gave 156 accepted on the default manifest and 5 of 5 on the LAP manifest
- Independent verifier: PASS after one rework; about 19,000 logged solves checked against brute force and 238 sampled proofs accepted by VeriPB
