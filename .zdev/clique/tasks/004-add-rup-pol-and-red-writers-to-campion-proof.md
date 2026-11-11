+++
schema_version = 1
id = "clique-004"
key = "proof-writers"
area = "clique"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = ["pbqp-050"]
+++
# Add rup, pol and red writers to campion-proof

## Outcome

`campion-proof` provides the family-free VeriPB 3.0 writers for `rup`, `pol` and `red` steps and for the conclusions that state bounds or infeasibility, with unit tests of the exact text and tier-2 tests in which VeriPB accepts small hand-written proofs.

## Context

The brief makes this task the owner of these writers, kept family-agnostic because PBQP's proof stage needs them too: pbqp-052, pbqp-053 and pbqp-055 depend on this task and use its API. `crates/campion-proof/src/lib.rs` writes OPB models and `soli` steps, and closes every proof with `conclusion NONE`. If some of these writers exist when the task starts, extend them into the API described here rather than adding a second form. Tier-2 tests follow `crates/campion-pbqp/tests/veripb.rs`: ignored, with `VERIPB` naming the binary, and run by `just veripb`. ADR 0010 governs the crate's role.

## Boundaries

- No family types; families build their steps on these writers behind their `proof` features.

## Done when

- [ ] The writers emit `rup`, `pol` (combining constraints by id with addition, multiplication, division and saturation), `red` with a witness and subproofs, and conclusions of bounds and of infeasibility, and unit tests pin their exact text.
- [ ] A tier-2 test runs VeriPB on small hand-written models with proofs that use each step, which it accepts, and on a wrong step, which it rejects with a verification error.
- [ ] `just veripb` runs campion-proof's tier-2 tests as well as PBQP's.

## Validation

- Run `just rust` and `just veripb`.
