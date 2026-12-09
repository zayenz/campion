# 0008. Tiered testing and the testkit

## Status

Accepted, 2026-11-04.

## Context

Algorithms must be tested against reference results, and some reference
solvers are external programs that are too slow or too heavy for every CI run
([Testing tiers](../testing-and-benchmarking.md#testing-tiers)).

## Decision

An unpublished `campion-testkit` crate holds the differential-testing
harness, proptest helpers, seeded random-number conventions and certificate
checks. Each family owns its instance generators and a brute-force oracle.
Tier 1, on every CI run, runs unit tests and property tests against the oracles.
Tier 2, opt-in or nightly, cross-checks against external solvers run as
subprocesses and checks proofs.

## Consequences

Ordinary CI stays fast and self-contained. External solvers are needed only
for tier 2. Generators serve both tests and benchmarks.

## Alternatives considered

Test helpers per family only, and a published testkit for downstream reuse.
