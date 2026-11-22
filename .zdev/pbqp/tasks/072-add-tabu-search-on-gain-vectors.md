+++
schema_version = 1
id = "pbqp-072"
key = "tabu"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-071"]
+++
# Add tabu search on gain vectors

## Outcome

Local search can run TabuCol-style tabu search with randomised tenure and aspiration on the descent task's gain vectors, as benchmark configuration `pbqp.ls_tabu`.

## Context

D10 and [primal-and-proofs.md](../background/primal-and-proofs.md) Q4 and the Recommended basic S4 plan put tabu after descent on the same gain vectors: an n×d move-delta table updated in O(degree·d), randomised tenure and aspiration. Build on the descent task's module and configuration. Read the [primal slice](../slices/primal.md).

## Boundaries

- Seeded and iteration-budgeted as descent is (D18).

## Done when

- [x] `pbqp.ls_tabu` runs, and its documentation states tenure, aspiration and budget.
- [x] Every reported solution passes the checker, repeated runs with one seed give identical results, and manifests run it on the gap, mid-sized and compiler manifests with the task result comparing primal integral and time to best-known against `pbqp.ls_descent`.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Added TabuCol-style tabu search on descent's gain vectors as pbqp.ls_tabu (experimental), with node tabu, randomised tenure and aspiration. Measured under load, it is worse than pbqp.ls_descent on gap, mid and compiler by primal integral and time to best-known.

Validation:

- just check passed (exit 0); local_search tests, clippy, registry test pass; 114 stored solutions pass the checker; same-seed runs identical; codex verifier PASS; zdev check ok; git diff --check clean.
