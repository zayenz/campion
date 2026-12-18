# 0016. Scheduling crates by model shape

## Status

Accepted, 2026-12-18. Records the scheduling split decided on 2026-11-11 and
the vallmo boundary as amended in ADR 0011 on 2026-12-09.

## Context

[ADR 0001](0001-library-first-crates-per-problem-class.md) gives each problem
class its own crate. Scheduling has many classes in the α|β|γ notation, but
they fall into a few model shapes. Scheduling also sits next to vallmo, which
needs scheduling building blocks for its propagators
([Relation to vallmo](../architecture.md#relation-to-vallmo)).

## Decision

Scheduling is three family crates, one per model shape. ADR 0001's one crate
per problem class is read as one crate per model shape.

| Crate | Model | Covers |
|---|---|---|
| `campion-project-scheduling` | Activities, durations, generalised precedences (minimum and maximum time lags), renewable resources | CPM and simple temporal networks, including RCPSP/max lag networks; classical RCPSP |
| `campion-machine-scheduling` | Jobs (p, r, d, w, prec, pmtn) on 1, P, Q or R machines with an objective; fixed intervals | Single and parallel machines, and the fixed-interval problems |
| `campion-shop-scheduling` | Jobs as operation sequences on machines (F, J, O); a solution is a set of machine orders on the disjunctive graph | Flow, job and open shops; depends on machine-scheduling for Carlier inside shifting bottleneck |

No shared resource crate exists until two families actually share code, not
merely similar ideas. Until then timetable profiles live in
project-scheduling and Jackson's preemptive schedule, Carlier and the Θ-trees
live in machine-scheduling.

The vallmo boundary follows ADR 0011 as amended on 2026-12-09:

- Campion owns solvers, bounds, relaxations and checks over fixed task data,
  with caller-owned workspaces and witness sets, such as earliest-completion
  envelopes, overload checks returning the violating set Ω, interval energy,
  timetable profiles and searches over a fixed instance.
- A family solver may propagate and search internally for its own problem
  class, as Carlier's branch and bound does over a fixed head/tail instance.
  That machinery stays private to the family.
- vallmo owns domain literals and reasons, edge-finding, not-first/not-last,
  Θ-Λ filtering and the other domain-narrowing rules, host propagation
  scheduling, and any general propagation or search API.

## Consequences

Each algorithm checks its own preconditions on its crate's model and returns a
typed error otherwise; there is no α|β|γ dispatcher. Shop scheduling depends
on machine-scheduling. Code that two families come to share must move into a
new shared crate at that point.

## Alternatives considered

- **One crate per α|β|γ class.** Far too fine: dozens of crates with
  overlapping models.
- **One scheduling crate.** Would need an early general model covering every
  shape, which ADR 0001 rejects.
- **A shared resource foundation crate now.** No code is shared yet.

## Condition to revisit

Two scheduling families share code, which calls for a shared crate.
