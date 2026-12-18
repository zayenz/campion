# 0010. VeriPB proof logging

## Status

Accepted, 2026-11-04.

## Context

Campion should eventually certify optimality and infeasibility, not just
solutions ([Proofs and certificates](../architecture.md#proofs-and-certificates)).

## Decision

Every family checks solutions through the core checking trait. Proofs of
optimality and infeasibility use pseudo-Boolean proof logging in the VeriPB
format. `campion-proof` provides OPB encoding helpers and a writer for proof
steps. Families opt in with a `proof` feature; `campion-clique` and
`campion-pbqp` have one. The `veripb` and `proof-check` recipes in the
`justfile` check proofs with VeriPB 3.0.2. The format also has the formally
verified checker CakePB, but Campion has not tried it.

## Consequences

One proof format serves graph problems and optimisation problems. Proofs require exact integer costs.

## Alternatives considered

A proof format chosen per family, and solution certificates only.
