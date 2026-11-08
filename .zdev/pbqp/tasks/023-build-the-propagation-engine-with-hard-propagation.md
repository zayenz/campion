+++
schema_version = 1
id = "pbqp-023"
key = "propagation-engine"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["pbqp-019"]
+++
# Build the propagation engine with hard propagation

## Outcome

A deterministic, staged propagation engine runs crate-private propagator classes in fixed priority order under a stopping policy, with hard ∞ propagation and the reductions as its first classes, and is the only scheduler in the crate.

## Context

Read D16 and D18 in `.zdev/pbqp/brief.md` and §2–§3 of [propagation and bounds](../background/propagation-and-bounds.md). Propagators are contracting and weakly monotonic, as in Gecode; order may change the result but not correctness, and running to a fixpoint is a policy, not a requirement. The priority classes are, cheapest first: hard propagation, elimination, NC, AC*, later classes, then global staged propagators that run only when every local queue is empty. Queues are FIFO with a fixed order. Each edge endpoint keeps a pending set of removed options, like a Gecode advisor, so a propagator revisits only what changed; residual supports are hints and are not trailed. Hard propagation is arc consistency on the static ∞ bitmasks of the base matrices, and removes options with the ∞ reason. All writes go through the kernel. The elimination class replaces the basic-reductions driver, and the heuristic runs the engine with only that class, so there is one scheduler. The elimination class takes the set of rules it runs: the heuristic uses R0, RE, RI, RII and RM; search uses R0, RE and RI by default, with RII optional (D16, open question 13) and RM not run during search.

Clarification during implementation: the per-endpoint pending sets serve AC*, as the brief says (D16), and arrive with it in pbqp-024. Hard propagation on the static ∞ masks queues edge endpoints and rechecks the live options at the far endpoint, because filtering by the removed options would cost as much as the support test it saves.

## Boundaries

- Keep the propagator traits crate-private; making them a public plug-in seam (D5) waits for a concrete user.
- Do not add NC or AC*; the next task adds them.

## Done when

- [x] A property test checks that the hard-propagation result equals a naive arc-consistency closure of the ∞ relations on generated instances.
- [x] Propagation never removes an option used by any finite-cost assignment, checked against brute force.
- [x] Two runs on the same input give identical states, and a stopping policy that ends before the fixpoint still leaves a sound state.
- [x] The reduction driver is gone and the heuristic runs through the engine; on generated instances every heuristic configuration returns the same solution and cost as before the change, and the existing reduction and heuristic tests pass.
- [x] The elimination class runs exactly its configured rules, tested with a set that leaves out RII.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added the crate-private propagation engine, the only scheduler: hard ∞ arc consistency, then the elimination class with configurable rules (R0/RE/RI always; RII and RM by flag), under a step-counted stop policy; the reduction driver is gone and the heuristic runs through the engine with byte-identical results against a fixture captured at the baseline. Per-endpoint pending sets are deferred to AC* in pbqp-024, as the brief ties them to AC*.

Validation:

- just check
- just msrv
- independent verification pass (codex gpt-6.1-sol, focused recheck after two corrections)
