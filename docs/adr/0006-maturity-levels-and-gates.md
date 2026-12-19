# 0006. Maturity levels and gates

## Status

Accepted, 2026-11-04. Amended 2026-11-14 and 2026-12-12.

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

A solver gets its registry entry, at experimental, in the task that makes it
runnable through a runner adapter. A promotion task later changes the level;
it does not add the entry. A test fails when a runnable solver has no entry.

Each family lists the algorithms that need entries in `runner::SOLVER_IDS`.
A new search with different guarantees, such as a future DDS for PBQP, is a
new solver: it gets its own id and an experimental entry when it lands. A
changed knob on the same algorithm, such as another branching heuristic or
restart policy, is a configuration. A configuration may have a runner id
for benchmark manifests, but it shares its algorithm's maturity and needs no
entry. PBQP lists these ids separately in `runner::CONFIGURATION_IDS`, so the
registry test reads the split from the family (amended 2026-12-12).

Ordinary new algorithms live at their final module path in their family's
crate. Speculative work, which may well be deleted, lives under
`experimental::` behind an `experimental` feature, excluded from default
features, the facade's defaults and the bindings. Bindings expose only preview
and stable algorithms, whatever their module. An experimental algorithm that
breaks CI is fixed or deleted. A new family crate stays unpublished until it
has a preview algorithm.

A family's brute-force oracle stays at its oracle module path at any maturity
level, because every family crate needs its oracle. The registry still records
its level, and the binding restrictions and promotion gates still apply.

### Amendment, 2026-11-14

The decision first placed all experimental code under `experimental::`.
Families instead built known algorithms in ordinary modules and, following
their briefs, registered them only on promotion, so runnable solvers went
unrecorded. The user settled the rule above instead: the entry comes with the
adapter, and `experimental::` is reserved for speculative work.

## Consequences

Experiments share CI, oracles and benchmarks with the rest of their family, and
promotion needs no code moves between crates. The registry lists every runnable
solver, so its maturity is always on record. The gates add work for every
algorithm, in proportion to its level.

## Alternatives considered

- Separate experimental crates. A cleaner boundary, but code moves on
  promotion and the copies drift apart.
- Experiments kept only on branches, which would cut them off from shared CI
  and benchmarks.
- A time limit on experimental status.
