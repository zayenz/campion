+++
schema_version = 1
id = "pbqp-125"
key = "i128-proofs"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
slice = "proofs"
blocked_by = ["pbqp-124"]
+++
# Log VeriPB proofs for i128 PBQP solves

## Outcome

Proof mode accepts i128 costs. Sequential DFS writes VeriPB proofs whose coefficients exceed the i64 range, and VeriPB accepts them, so i128 results are certified as D2 plans.

## Context

D2 (user, 2026-11-22) certifies i128 only once this task lands, and the i128-costs task makes proof mode refuse i128 until then. The proof pipeline is i64 throughout. crates/campion-proof writes i64 OPB coefficients and does bounded i128 and u128 arithmetic internally. The PBQP encoding and step logging live in crates/campion-pbqp/src/proof.rs behind the proof feature (`ProofCost`, ADR 0010). The proofs slice's i64-only boundary changes with this task. Every logged step (D19's local-polytope encoding, cost moves, pruning and the RII and RM red proofs) needs coefficients that can hold i128 costs and their sums without overflow in the writer.

User decision of 2026-12-01: proof steps use i128 coefficients, degrees and bounds and u128 `pol` factors for both i64 and i128 costs, and the proof log computes them with checked arithmetic in a few helpers; a step that would leave that range is `ProofError::CoefficientRange`. Since VeriPB's integers are unbounded, nothing wider is needed. `EncodeError::UncertifiedCosts` and `ProofError::UncertifiedCosts` stay, with the message "these costs have no proof logging yet", though no cost type returns them now. The Δ-certificate, `root_bound` and `record_certificate` stay i64-only. `just veripb` stays out of `just check`. The brief records this in D2, D19 and Q11.

## Boundaries

- campion-proof stays family-free (ADR 0010).
- i64 proofs stay byte-identical.

## Done when

- [x] campion-proof and the PBQP proof logger write coefficients wide enough for i128 costs, and the docs state the supported coefficient range. A step whose coefficient would leave that range is a typed error, never a wrapped value.
- [x] VeriPB accepts the proofs, including RII and RM steps, of brute-forceable fixtures whose costs exceed the i64 range, both proved optimal and stopped at a limit.
- [x] The i64 proof fixtures produce byte-identical files before and after the change.
- [x] D2's certification sentence and the proofs slice boundary name i128.

## Validation

- Run `just check` and `just veripb`.

## Result

Proof mode accepts i128 costs. campion-proof writes i128 coefficients (u128 pol factors), still family-free; the PBQP encoding and logger are generic over i64 and i128 and do every cost-derived step through checked helpers, so a step outside the range stops the solve with ProofError::CoefficientRange before any wrong number is written. The i128 refusals are lifted in proof.rs, write_opb, runner::ProvedExact<C> and the CLI; UncertifiedCosts stays with a type-neutral message for Lex. Docs (campion-proof, proof.rs coefficient range, D2, D19, Q11, proofs slice, architecture, dfs-bab page) name i128. Certificates stay i64-only.

Validation:

- Verifier-2 PASS after verifier-1 FAIL (stopped RII/RM i128 proofs were not exercised; now a two-node limit with assertions in both tiers). just check and just veripb pass; i64 proof outputs byte-identical to the baseline (diff -rq shows only the new veripb-i128 directory); tier-2 VeriPB accepts finished and stopped i128 proofs with RII and RM steps; fmt, clippy, git diff --check, zdev check.
