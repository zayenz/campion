+++
schema_version = 1
id = "pbqp-122"
key = "root-bound-with-certificate"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-023"]
+++
# Compute a PBQP root bound with its Δ-certificate without searching

## Outcome

A public function returns PBQP's root lower bound with its Δ-certificate without searching, and the exact solvers keep the certificate as their outcome's dual witness instead of dropping it in the adapters.

## Context

Follows the core outcome redesign (`structure-023`). `exact::Solved.certificate` (`exact.rs`, `certificate.rs`) is a reparametrisation that proves the root bound, i64 only and `None` when RII or RM created an edge; `Certificate::check` verifies it independently, but only tests call it, and the runner adapters drop it with `.report`. The reported bound can be larger than the root bound, so say which bound the witness proves. User decision of 2026-11-22: dual bounds serve uses beyond the optimal value, such as pruning in an outer search.

## Done when

- [ ] A bound-only function returns the root bound and its certificate, and `Certificate::check` accepts it on generated instances and rejects a tampered one.
- [ ] Exact solver outcomes carry the certificate as their dual witness, and the run record keeps it, with the bound it proves stated.

## Validation

- `just rust`
