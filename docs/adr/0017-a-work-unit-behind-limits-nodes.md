# 0017. A work unit behind `Limits::nodes`

## Status

Accepted, 2026-12-23. Records the rule decided on 2026-12-12 after the external
review.

## Context

`campion_core::Limits` holds a time limit and a node limit, and
`campion_core::Statistics::nodes` reports the work a solve spent. The core
documentation called both "search nodes", but the families had drifted apart:

- PBQP, clique and the scheduling searches counted search nodes or decoded
  schedules and stopped at the node limit.
- Lloyd and Hamerly counted iterations and applied the tighter of
  `Limits::nodes` and `Options::max_iterations`, while mini-batch, e-means and
  FasterPAM reported batches or passes in `statistics.nodes` but ignored the
  node limit, and k-means 1-D counted nothing.
- 83 of the 111 runner adapters, every polynomial algorithm and constructive
  rule among them, accepted a node limit and ignored it, so a run record could
  show a node limit that no solver had applied. Only the PBQP RN and beam RN
  adapters refused one.

A node limit is the only limit that stops a deterministic solve at the same
point on every run, so benchmarks and tests depend on it meaning something
definite. [Work limits](../conventions.md#work-limits) states the rule that
follows.

## Decision

- `Limits` stays `{ time, nodes }`. `campion-core` adds no iteration limit and
  no other field; only its documentation changes, to say that `nodes` counts a
  work unit that each solve's documentation names.
- Each algorithm that takes `Limits` names its unit, such as one search node,
  one completed iteration, one training batch, one pass, one move or one
  decoded schedule. `Statistics::nodes` counts that unit, and a node limit caps
  it. Where `Options` also caps the same work, the tighter cap applies.
- A zero node budget may return a checked witness the algorithm already has;
  otherwise the outcome is `Unknown`.
- An algorithm with no meaningful partial output runs to completion and says
  so. `campion_runner::Adapter::check_limits` refuses a node limit by default,
  with an `unsupported_option` refusal, before the runner opens the instance.
  An adapter whose solver counts work overrides it to accept the limit and
  names the unit there.

## Consequences

- A new adapter refuses a node limit until its author opts in, so an ignored
  node limit can no longer reach a run record.
- A caller of `campion_runner::run` or a benchmark manifest that sets
  `node_limit` for a solver that runs to completion now gets a refusal instead
  of a record. No committed manifest sets `node_limit`, and the command line
  and the bindings pass node limits only to solvers that enforce them.
- The record schema does not change: a refusal already has a record form.
- Some deterministic stops stay as they were and are documented as exceptions:
  Carlier always evaluates its root, so a zero budget reports one node and
  Schrage's schedule; Lloyd and Hamerly still run one pass under an expired
  time limit, while a zero node budget gives `Unknown`; PBQP LNS's start
  descent and fusion's RN and beam setup run outside the node budget.
- Cancellation stays a separate concern, which `structure-026` adds beside
  `Limits`.

## Alternatives considered

- **An iteration limit in `campion-core`.** It would give heuristics a second
  cap beside `nodes` whose meaning still varies by algorithm, and every caller
  would have to know which of the two a solver reads.
- **An accepting override on each adapter that refuses.** The default would
  stay permissive, so a new adapter would ignore a node limit unless its
  author remembered to refuse it.
