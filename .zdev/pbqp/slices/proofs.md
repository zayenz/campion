+++
schema_version = 1
key = "proofs"
area = "pbqp"
title = "S6: VeriPB proof logging"
+++
# S6: VeriPB proof logging

## Objective

Sequential DFS branch and bound writes VeriPB proofs in the local-polytope encoding (D19) that check on the benchmark subset: first the steps that need only pol, soli and RUP, then red proofs for RII and RM after open question 11 is answered.

## Boundaries

- Starts after the per-node speed-ups (perf-record); S6 is complete when proof-rm, proof-study and proof-bindings are, and S3 waits for all three (D14 order).
- Proofs are for i64 only (D2); f64 and every feature without a proof step are refused in proof mode with a typed error.
- campion-proof is family-free; the PBQP encoding and step logging live in campion-pbqp behind its proof feature (ADR 0010).
- Sequential search only; parallel proofs are S7 research.
- VeriPB is the only checker needed; CakePB is out of scope (user, 2026-11-11).
- From the end of the first step on, every new propagator, reduction or search strategy lands with its proof step or an explicit refusal (D9).
