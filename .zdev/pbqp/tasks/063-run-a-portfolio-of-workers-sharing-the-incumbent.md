+++
schema_version = 1
id = "pbqp-063"
key = "portfolio"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "high"
slice = "parallel"
blocked_by = ["pbqp-059", "pbqp-061"]
+++
# Run a portfolio of workers sharing the incumbent

## Outcome

An exact solve can run an ordered list of worker configurations on threads that share the incumbent, with a text form in the registry, as benchmark configuration `pbqp.portfolio`, and stops with a proved result when one worker exhausts its search.

## Context

D12 in `brief.md` settles the portfolio: an ordered list of worker values truncated by the thread count, each naming its strategy and options, phase eligibility and smallest thread count, held in the D6 registry with a text form so experiments need no rebuild and no enum per experiment; long-lived workers; diversity from restart policy and value choice. The shared, versioned incumbent with offer-before-prune already exists (`crates/campion-pbqp/src/search/incumbent.rs`, pbqp-034), as do `Send` search state and per-worker observer events carrying a worker id (D19). [portfolio-lessons.md](../background/portfolio-lessons.md) §1 explains the false-optimality defects to avoid: a worker may claim exhaustion only for a search pruned with bounds read from the incumbent, and work limits add up across workers. The thread count is a PBQP solve input, like the discrepancy limit of D7, not a change to `campion_core::Limits`. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Proof mode refuses any configuration with more than one worker (D12, S7 for merged proofs).
- Only the incumbent is shared here; shared root removals wait for open question 16.
- No global mutable state; one-thread runs use the same mechanism.

## Done when

- [ ] Exact inputs take a thread count, and a worker list with a parsed and printed text form selects the workers; `pbqp.portfolio` names a default list of existing configurations, including an HBFS worker and a restart worker, with distinct seeds.
- [ ] The solve stops when a worker exhausts its search, reports the incumbent as optimal or the instance as infeasible only on that basis, and otherwise reports the best bound the workers prove.
- [ ] The exact-search oracle checks run the portfolio with 1, 2 and 4 threads, and a stress test with many short runs finds no wrong optimum or infeasibility.
- [ ] Manifests run `pbqp.portfolio` at 1, 2, 4 and 8 threads on the gap and compiler manifests, with proven optima agreeing with toulbar2.

## Validation

- Run `just check`.
- Run `just bench` and `just crosscheck-toulbar2` on the new manifests from a clean checkout, on the M1 Max with one run at a time.
