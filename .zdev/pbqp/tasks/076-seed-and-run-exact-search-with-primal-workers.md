+++
schema_version = 1
id = "pbqp-076"
key = "primal-workers"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-072", "pbqp-074", "pbqp-063", "pbqp-098"]
+++
# Seed and run exact search with primal workers

## Outcome

Exact configurations can seed their upper bound with local search after RN, and portfolio worker lists can include local-search and LNS workers that share the incumbent with branch and bound.

## Context

D10 and D12 in `brief.md` say local search and LNS share the incumbent with branch and bound: B&B solutions seed them and theirs tighten the B&B bound, and a primal portfolio member is just a configuration ([primal-and-proofs.md](../background/primal-and-proofs.md), Recommended basic S4 plan, step 3). `exact::Config::seed` takes an RN configuration today (`exact.rs`). The portfolio task's worker list has a text form; add worker kinds for local search and LNS. [portfolio-lessons.md](../background/portfolio-lessons.md) §2 notes the incumbent's assignment must be cheap to read as the LNS source, and that an LNS worker may keep a small elite pool. In sequential proof mode a seed is a solution logged with `soli` (D19). pbqp-098 adds fusion as a worker kind that this task can offer.

## Boundaries

- Primal workers only offer solutions; only complete search workers can prove optimality (D12).
- Proof mode accepts the local-search seed in sequential solves and keeps refusing multi-worker lists.

## Done when

- [x] An exact configuration can name a local-search seed, and VeriPB accepts proofs of a seeded sequential solve on the brute-forceable fixtures.
- [x] Portfolio worker lists accept local-search and LNS workers, and a benchmark-only list combining them with the default branch and bound is named.
- [x] The exact-search oracle checks cover the seeded configuration and the list, and manifests run them on the gap and compiler manifests.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Exact configurations can seed their upper bound with local search after RN (pbqp.dfs_bab_wdeg_edac_ls), and portfolio worker lists accept local-search, LNS and fusion workers that share the incumbent and never prove; pbqp.portfolio_primal combines them with the default B&B. Primal workers' setup does not poll the shared stop, which delays portfolio completion (5.15 s against 2.18 s on sqlite3VdbeExec.1, measured under load).

Validation:

- just check and just veripb passed
- just bench ran the four new gap and compiler manifests and their baselines one at a time from the clean snapshot pbqp-076-measure; results in primal-and-proofs.md
- independent verifier PASS
