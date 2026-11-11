+++
schema_version = 1
id = "pbqp-071"
key = "descent"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-069"]
+++
# Add descent with restarts on gain vectors

## Outcome

A local-search solver improves an initial solution by ICM/min-conflicts descent with seeded restarts on incrementally maintained gain vectors, as benchmark configuration `pbqp.ls_descent`.

## Context

D10 in `brief.md` and [primal-and-proofs.md](../background/primal-and-proofs.md) Q4 settle the design: per node and option, a gain pair of (∞ count, finite sum) updated in O(degree·d) per move, moves compared lexicographically with violations first rather than with a big-M penalty, descent with restarts, seeded and iteration-budgeted in deterministic use. D19 provides adjacency iteration as (neighbour, edge, orientation) and O(1) oriented matrix entries (`crates/campion-pbqp/src/working.rs`, `model.rs`). The RN heuristic in `heuristic.rs` gives the start; follow its configuration and runner wiring (pbqp-020) for a benchmark-only id, with a time or iteration limit. Read the [primal slice](../slices/primal.md).

## Boundaries

- Seeded per run; the same seed and iteration budget give the same result (D18).
- No registration; costs are reported by the checker, never from the gain sums.

## Done when

- [ ] `pbqp.ls_descent` runs from the RN solution, and its documentation states the move rule, restart rule and budget.
- [ ] A property test shows the gain vectors equal a recomputation from scratch after random move sequences, including ∞ entries.
- [ ] Every reported solution passes the checker, repeated runs with one seed give identical results, and manifests run it on the gap, mid-sized and compiler manifests with the task result reporting primal integral and time to best-known against `pbqp.rn_llvm`.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
