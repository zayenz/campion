+++
schema_version = 1
id = "graph-083"
key = "feedback-arc-set"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Add a greedy feedback arc set

## Outcome

A library function finds a feedback arc set of a digraph by the Eades-Lin-Smyth greedy order.

## Context

Stage G12 of the [Classical toolbox](../brief.md#classical-toolbox-2026-11-11). The greedy Eades-Lin-Smyth order makes its backward arcs a feedback arc set. `scc::topological_order` ignores self-loops, so every self-loop is placed in the set explicitly and checked separately. It is a building block, with no registry entry, command or manifest ("Registered or not" in the brief's Classical toolbox).

## Done when

- [ ] Every self-loop is in the returned set, and the remaining non-loop arcs admit a topological order, confirmed by `topological_order`, on generated digraphs.
- [ ] The set never exceeds the self-loop count plus floor(non-loop arcs / 2) on generated digraphs, and it is empty on DAGs.

## Validation

- Run `just rust`.
