# 0010. VeriPB proof logging

## Status

Accepted, 2026-11-04.

## Context

Campion should eventually certify optimality and infeasibility, not just
solutions ([Proofs and certificates](../architecture.md#proofs-and-certificates)).

## Decision

Every family checks solutions through the core checking trait. Proofs of
optimality and infeasibility use pseudo-Boolean proof logging in the VeriPB
format. `campion-proof` will provide OPB encoding helpers and a writer for
proof steps, built when the first family needs it. Families opt in with a
`proof` feature. Proofs are checked with VeriPB or CakePB in tier 2 tests.

## Consequences

One proof format serves graph problems and optimisation problems, and has a
formally verified checker. Proofs require exact integer costs.

## Alternatives considered

A proof format chosen per family, and solution certificates only.
