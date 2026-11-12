+++
schema_version = 1
id = "pbqp-105"
key = "proof-clause-pairs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = ["pbqp-051", "pbqp-104"]
+++
# Encode pure-constraint pairs as clauses

## Outcome

The OPB model writes each pure-constraint pair as binary clauses, as D19 now requires, and proof logging introduces such a pair's entry literals and marginals by `red` when a Δ or an elimination first touches it. VeriPB then accepts proofs on compiler-track instances at a fraction of today's model size.

## Context

The user amended D19 on 2026-11-12 after pbqp-051. On the compiler track every pair is 0/∞. The D19 model there totals 1.69 GB, and its largest instance takes VeriPB 8.5 GB just to load. With clause-encoded pairs the track shrinks to 34 MB. CELAR and large-domain grids have no such pairs and are unchanged. [primal-and-proofs.md](../background/primal-and-proofs.md) Q1 has the measurements and the method: a pair whose finite entries all cost the same becomes one `¬x_i_a ∨ ¬x_j_b` clause per forbidden pair. A nonzero common cost must still reach the objective, and that is part of this task.

The encoder is `crates/campion-pbqp/src/proof/encoding.rs`. The logger is `proof/log.rs`, `log/search.rs` and `log/residuals.rs`. Its clean-D cancellations and hinted RUPs (pbqp-104) assume every pair has entry literals and marginals, so they must handle a pair that has none until it is introduced:
- An ∞-support removal on a clause pair can hint the forbidden-pair clauses directly.
- The first cost move on a clause pair triggers the `red` introduction: entry literals defined from the two option literals, then the marginals. The certified-DP pattern in Q2 (Variable elimination) and pbqp-051's checked `red` recipes show the steps.

The family-free writers are in `campion-proof`. VeriPB is checked on demand only (user, 2026-11-11). Read the [proofs slice](../slices/proofs.md).

## Boundaries

- Search, its node counts and solves without proofs are unchanged.
- RII and RM stay refused in proof mode. pbqp-055 builds on this encoding.

## Done when

- [x] The OPB writer encodes pure-constraint pairs as clauses, and tier-1 tests show that the model's optimum and feasible set equal the brute-force ones on generated instances with such pairs, including a nonzero common cost.
- [x] Proofs introduce a clause pair's literals by `red` when they are first needed. Tier-1 proofs on instances whose clause pairs receive Δ moves check, and a tier-2 check runs VeriPB with every proof accepted.
- [x] The proof manifest gains compiler-track instances that finish within its limit, and VeriPB accepts every proof of the manifest within proof-check's timeout.
- [x] The task result reports model size before and after for the compiler track, and proof size and VeriPB time for the manifest.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

The OPB model writes pure-constraint pairs (all finite entries cost the same, tested on the summed table) as one clause per forbidden entry, with their common costs as an objective constant. Proofs introduce such a pair's entry literals and marginals by red (eagerly when its excess over the kernel's shift is positive, lazily on its first cost move) and move the definitions to the core to work around a VeriPB 3.0.2 propagation bug after deletions. The compiler track's models shrink from 1.69 GB to 34 MB, and four compiler instances join the proof manifest.

Validation:

- just check passed; just veripb passed (12 tests); just proof-check: 26 accepted, 0 rejected, 0 timeouts; 75 finished plain runs match 73dd813's node counts; independent Codex verification PASS, reproducing the VeriPB deletion issue and the core-move fix, rejecting a mutated introduction step, and rechecking CELAR6-SUB0 dfs-bab in 108.8 s
