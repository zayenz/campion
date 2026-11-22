+++
schema_version = 1
id = "pbqp-125"
key = "i128-proofs"
area = "pbqp"
status = "open"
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

## Boundaries

- campion-proof stays family-free (ADR 0010).
- i64 proofs stay byte-identical.

## Done when

- [ ] campion-proof and the PBQP proof logger write coefficients wide enough for i128 costs, and the docs state the supported coefficient range. A step whose coefficient would leave that range is a typed error, never a wrapped value.
- [ ] VeriPB accepts the proofs, including RII and RM steps, of brute-forceable fixtures whose costs exceed the i64 range, both proved optimal and stopped at a limit.
- [ ] The i64 proof fixtures produce byte-identical files before and after the change.
- [ ] D2's certification sentence and the proofs slice boundary name i128.

## Validation

- Run `just check` and `just veripb`.
