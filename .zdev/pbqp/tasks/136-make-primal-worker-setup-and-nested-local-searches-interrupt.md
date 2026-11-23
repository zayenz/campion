+++
schema_version = 1
id = "pbqp-136"
key = "interrupt-primal-setup"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = []
+++
# Make primal-worker setup and nested local searches interruptible

## Outcome

Primal workers respond to the shared stop during their setup and nested local searches, so a portfolio with primal workers ends promptly once its exact worker proves, a limit is reached or the observer stops it.

## Context

pbqp-076 added local-search, LNS and fusion workers to portfolio lists (primal-and-proofs.md, 'Measured primal workers (pbqp-076)'). Their setup does not poll the shared control: local_search.rs runs RN before polling; lns.rs starts an unlimited standalone descent and computes the min-fill decomposition before checking remaining limits; fusion.rs runs RN, standalone local searches and beam RN, and its refills also lack the parent stop. On sqlite3VdbeExec.1 the primal portfolio took 5.15 s against 2.18 s for the exact portfolio, waiting for that setup after the exact worker had proved the optimum (measured under load). These paths can also overrun a wall-time limit by seconds. Read the [primal slice](../slices/primal.md).

## Boundaries

- Preserve standalone algorithm behaviour and deterministic results when no stop is requested.
- Keep primal workers unable to prove optimality or infeasibility (D12).

## Done when

- [ ] No new setup stage starts after the shared control requests stopping.
- [ ] RN, beam RN, the min-fill decomposition and nested local searches poll the parent control at documented, bounded work intervals.
- [ ] Proof completion, observer cancellation, time limits and exhaustion of the last exact worker all stop these computations, and focused tests show cancellation during setup.
- [ ] The task result reports a retained sqlite3VdbeExec.1 comparison of completion time for the primal and exact portfolios, with load readings.

## Validation

- Run `just check`.
- Run the focused large-instance comparison from a clean checkout, one run at a time, recording the one-minute load.
