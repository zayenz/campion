# 0006. Maturity levels and gates

## Status

Accepted, 2026-11-04.

## Context

Campion should hold experimental algorithms without becoming a junk drawer
([Maturity](../architecture.md#maturity)).

## Decision

Every algorithm is experimental, preview or stable, recorded in the registry
`algorithms.toml`.

- **Experimental:** a registry entry with its source or paper, tests against
  the family's oracle, and a runner adapter.
- **Preview:** property and cross-check tests, recorded benchmark results, a
  documentation page, and access from the command line.
- **Stable:** a reviewed API, Python and C++ bindings, and semver guarantees.

Experimental code lives in its own family's crate under `experimental::`
behind an `experimental` feature. It is excluded from default features, the
facade's defaults and the bindings. An experimental algorithm that breaks CI is
fixed or deleted. A new family crate stays unpublished until it has a preview
algorithm.

A family's brute-force oracle is exempt from the module and feature placement,
because every family crate needs its oracle. It stays at its oracle module path
at any maturity level. The registry still records its level, and the binding
restrictions and promotion gates still apply.

## Consequences

Experiments share CI, oracles and benchmarks with the rest of their family, and
promotion needs no code moves between crates. The gates add work for every
algorithm, in proportion to its level.

## Alternatives considered

- Separate experimental crates. A cleaner boundary, but code moves on
  promotion and the copies drift apart.
- Experiments kept only on branches, which would cut them off from shared CI
  and benchmarks.
- A time limit on experimental status.
