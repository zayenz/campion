# 0014. Graph algorithms in a foundation crate

## Status

Accepted, 2026-11-05. Amended 2026-11-11, 2026-12-12 and 2026-12-18.

## Context

The architecture planned `campion-graph` as a foundation crate, created when
PBQP or a second family needed it. The user now wants a set of graph algorithms
for their own sake, while PBQP keeps its own mutable graph and does not need
this crate. The maturity gates were also written for families, so it was unclear
how an algorithm in a foundation crate would reach preview
([Crates and layers](../architecture.md#crates-and-layers)).

## Decision

`campion-graph` is created now. The request for graph algorithms is its need.

It holds graph data structures and the polynomial algorithms that are building
blocks of others: spanning trees, matching, flows, cuts, traversal and
connectivity. Although it is a foundation crate, it follows the family rules:
the family features, an oracle, a registry entry per solver, the maturity gates,
and an adapter behind a `runner` feature. Building blocks that solve no problem
of their own, such as union-find, need no entry.

A standalone library result, such as girth in `campion-path-search` or closure
in `campion-graph`, gets a runner adapter, and with it a registry entry, only
when a command and a benchmark would be useful. Without an adapter it is still
an algorithm with its own tests, not an inert data structure, and it needs no
entry until the adapter lands (amended 2026-12-12).

A group of graph algorithms becomes a family crate on `campion-graph` when it is
a problem class in its own right. `campion-path-search` is the first, for
shortest and longest paths. NP-hard solvers, such as maximum clique, are always
families.

## Consequences

Graph algorithms get the same tests, benchmarks and bindings as any other
solver, and `campion graph …` joins the command line. `campion-graph` depends on
`campion-runner` behind a feature, as families do. A foundation crate cannot use
a family, so an algorithm in `campion-graph` cannot use Dijkstra from
`campion-path-search`; shared pieces such as heaps live in `campion-graph`.
Min-cost flow will be a family, `campion-flow`, because it has a model of its
own (supplies, lower bounds and costs), the DIMACS `p min` format and several
solvers. The original reason, that it needs Dijkstra, was weak: the assignment
solver already runs its own Dijkstra-like search inside `campion-graph`
(amended 2026-11-11).

## Alternatives considered

- Every problem class as a family from the start, with `campion-graph` holding
  only data structures. It is cleaner, but creates several crates before any of
  them has grown its own formats. Modules can still move out later.
- Exempting foundation crates from the gates. Their algorithms would then have
  no benchmarks, command line or bindings.

## Condition to revisit

Split a module of `campion-graph` into a family when it grows a model and
formats of its own, as matching or flows might.

Assignment meets this condition: it has the `p asn` format and several solvers
(shortest augmenting path, bottleneck, k-best and forced-pair costs). It stays
in `campion-graph` by decision, with matching and graph storage, after the
external review of 2026-12-12. Graph matching, dense potentials and shared edge
ids remain central to assignment, and a new crate would touch PBQP's
`search/clique_slot.rs`, machine scheduling, the bindings and format routing
without changing an algorithm. Reopen this when assignment needs a standalone
model of its own or a dependency that `campion-graph` should not carry
(amended 2026-12-18).
