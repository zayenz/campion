+++
schema_version = 1
id = "pbqp-122"
key = "root-bound-with-certificate"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-023"]
+++
# Compute a PBQP root bound with its Δ-certificate without searching

## Outcome

A public function returns PBQP's root lower bound with its Δ-certificate without searching, and the exact solvers keep the certificate as their outcome's dual witness instead of dropping it in the adapters.

## Context

Follows the core outcome redesign (`structure-023`). `exact::Solved.certificate` (`exact.rs`, `certificate.rs`) is a reparametrisation that proves the root bound, i64 only and `None` when RII or RM created an edge; `Certificate::check` verifies it independently, but only tests call it, and the runner adapters drop it with `.report`. The reported bound can be larger than the root bound, so say which bound the witness proves. User decision of 2026-11-22: dual bounds serve uses beyond the optimal value, such as pruning in an outer search. User decision of 2026-11-30: the certificate in the run record is opt-in; by default the record keeps only the root bound it proves, so records stay small.

## Done when

- [x] A bound-only function returns the root bound and its certificate, and `Certificate::check` accepts it on generated instances and rejects a tampered one.
- [x] Exact solver outcomes carry the certificate as their dual witness, and the run record keeps it, with the bound it proves stated.

## Validation

- `just rust`

## Result

exact::root_bound returns the root lower bound with its Δ-certificate without searching, at the caller's propagation level, unseeded and without the optional root passes. Exact outcomes carry Option<Bound<C, Certificate>> as their dual witness: the root bound in the caller's scale, kept only when the root ended stable, and possibly weaker than the reported bound. Run records keep {"root_bound": N} by default and the full certificate, in a stable JSON form that reads back and checks, when record_certificate is set (Rust builder, manifest option, CLI --record-certificate), per the user's decision of 2026-11-30.

Validation:

- Proptest root_bound certificates check and bound every allowed assignment; tampered certificates rejected (in memory and stored); record tests for Exact, ProvedExact, ParallelExact and Portfolio with the option on and off; bench and CLI end-to-end; just rust, just python, just cpp; second independent verification PASS.
