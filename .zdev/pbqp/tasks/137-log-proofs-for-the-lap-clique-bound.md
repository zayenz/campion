+++
schema_version = 1
id = "pbqp-137"
key = "clique-lap-proof"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = []
+++
# Log proofs for the LAP clique bound

## Outcome

Proof mode accepts `pbqp.dfs_bab_wdeg_edac_lap`: it logs the clique slot as a `pol` over derived clique-resource at-most-one constraints and the integral LAP duals, logs each forced-pair removal and each slot failure or floor-pruned close, and VeriPB accepts the proofs.

## Context

pbqp-100 took outcome (b): proof mode refuses the slot with `ProofError::CliqueBound` ([toulbar2-gap.md](../background/toulbar2-gap.md) §11, item 4). The missing derivations are: (1) each AMO_{Q,r} by the induction of Dold, Katsirelos et al. (CP 2026) needs a binary clause x_ia + x_jb ≤ 1 per ∞ pair, which clause-encoded pairs have under D19 but tuple-encoded pairs do not, so it must be derived from their y marginals and the exactly-one constraints; (2) a forced-pair removal needs the duals of the LAP with its row restricted to the removed option, which `compute_forced_costs` does not give; (3) the log keeps no slot-raised objective C_slot per frame and has no hints for a slot failure or a node closed by the slot's floor. The pbqp-100 plan's proof section (option (a)) sketches the per-node `pol`: D_slot = D + Σ u'ᵢ·EOᵢ + Σ (−v_r)·AMO_{Q,r}, with dead options cleaned by the existing `residuals.rs` cancellations. VeriPB runs only through its explicit recipes. Read the [search slice](../slices/search.md).

## Boundaries

- Keep the slot's search behaviour and certificate unchanged; only proof mode changes.
- Combinations that proof mode already refuses (VAC with RII or RM, and the slot with DEE unless the dominance deaths have a residual cancellation) may stay refused with typed errors.

## Done when

- [ ] `solve_with_proof` accepts `pbqp.dfs_bab_wdeg_edac_lap` under DFS and Luby restarts, and VeriPB accepts its proofs on brute-forceable fixtures, including a pigeonhole clique, overlapping cliques and a tuple-encoded pair.
- [ ] `benchmarks/pbqp-proof.toml` or a new proof manifest includes the configuration, and the proof-check recipe accepts its proofs on the five previously unproved compiler instances, or the task result records which instances exceed the recipe's timeout.

## Validation

- Run `just check` and `just veripb`.
- Run the proof-check recipe on the proof manifest from a clean checkout.
