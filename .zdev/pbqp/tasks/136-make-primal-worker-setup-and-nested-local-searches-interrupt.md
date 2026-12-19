+++
schema_version = 1
id = "pbqp-136"
key = "interrupt-primal-setup"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "high"
slice = "primal"
blocked_by = []
+++
# Make primal-worker setup and nested local searches interruptible

## Outcome

Primal workers respond to the shared stop during their setup and nested local searches, so a portfolio with primal workers ends promptly once its exact worker proves, a limit is reached or the observer stops it.

## Context

pbqp-076 added local-search, LNS and fusion workers to portfolio lists (primal-and-proofs.md, 'Measured primal workers (pbqp-076)'). Their setup does not poll the shared control. In `lns.rs`, `Search::run` (around lines 262–293) starts descent with `Limits::default()`, unlimited, and `repair_neighbourhoods` builds the min-fill decomposition before checking remaining limits; yet the repair already passes the parent control (`parent: self.shared.map(Shared::control)`, around line 372). `local_search.rs` runs RN before polling. `fusion.rs` runs RN, standalone local searches and beam RN, and its refills also lack the parent stop. On sqlite3VdbeExec.1 the primal portfolio took 5.15 s against 2.18 s for the exact portfolio, waiting for that setup after the exact worker had proved the optimum (measured under load). These paths can also overrun a wall-time limit by seconds.

Do this now, independently of any public cancellation-token design (structure-026; decided 2026-12-12 after the external review). Pass the same parent stop condition through setup, beam and refill work in `local_search.rs`, `lns.rs` and `fusion.rs`, and poll inside the longer loops, not only between stages. Stop new work as soon as the exact proof or the observer requests it. Keep publishing checked complete incumbents that were found before the stop. Do not conflate one exact worker's completion with cancellation of the whole proof: the stop that ends primal work is the portfolio's, set once proof coverage is established or a limit or the observer ends the solve. Read the [primal slice](../slices/primal.md).

## Boundaries

- Preserve standalone algorithm behaviour and deterministic results when no stop is requested.
- Keep primal workers unable to prove optimality or infeasibility (D12).

## Done when

- [x] No new setup stage starts after the shared control requests stopping.
- [x] RN, beam RN, descent inside LNS, the min-fill decomposition, fusion refills and nested local searches poll the parent control at documented, bounded work intervals.
- [x] Focused tests cause a stop at a known event (proof completion, observer cancellation, a node or time limit, and exhaustion of the last exact worker) and check that no later phase starts and that every published incumbent is complete and checked; the tests assert phase order, not millisecond deadlines.
- [x] The task result reports a retained sqlite3VdbeExec.1 comparison of completion time for the primal and exact portfolios, with load readings.

## Validation

- Run `just check`.
- Run the focused large-instance comparison from a clean checkout, one run at a time, recording the one-minute load.

## Result

Primal workers now poll the portfolio's shared control before and during setup: RN and beam RN, min-fill (new campion-graph min_fill_until), LNS's start descent and decomposition, fusion's local searches, beam and decomposition, and nested refills. Poll points are documented; standalone results are unchanged. Median primal tail after a proof on sqlite3VdbeExec.1 fell from 2.62 s to 0.10 s (note in background/primal-and-proofs.md).

Validation:

- Independent verifier PASS: cargo test -p campion-pbqp --all-features (740), cargo test -p campion-graph, clippy -D warnings, fmt check, git diff --check; implementer just rust passed; retained comparison in campion-evidence/campion/pbqp-136.
