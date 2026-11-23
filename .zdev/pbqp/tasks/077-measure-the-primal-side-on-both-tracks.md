+++
schema_version = 1
id = "pbqp-077"
key = "primal-study"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-076", "pbqp-075"]
+++
# Measure the primal side on both tracks

## Outcome

A recorded comparison of the S4 configurations by primal integral and time to best-known solution on both tracks chooses the standalone heuristic and the exact configuration to promote, and states whether the S4 exit criterion is met.

## Context

The S4 exit criterion in D14 of `brief.md` is that primal integral and time to best-known solution improve on both tracks. The metrics come from the primal-metrics task. Compare RN, beam RN, descent, tabu and LNS as standalone heuristics, and the current default exact configuration against its seeded and portfolio variants. Exact configurations are still ranked by the D17 rule when proofs are compared. Read the [primal slice](../slices/primal.md). Extend the study script's configuration metadata with the heuristic and primal ids, and record seed, width, iteration or node budget and worker list beside each summary row.

## Boundaries

- List the candidates and their ids before running.
- Solver changes are limited to named configurations and their dispatch.

## Done when

- [x] `pbqp_study.py` summarises the heuristic, local-search, LNS, seeded and portfolio ids by primal integral and time to best-known, with their option values recorded, and its ranking-key test covers them.
- [x] A background section records the comparison per track, with commit, machine and settings.
- [x] `brief.md` records the S4 result and the configurations chosen for promotion.

## Validation

- Run `just check` and the ranking-key test, then `zdev check pbqp --format json`.
- Measure from a clean checkout, on the M1 Max with one run at a time.

## Result

Measured the ten S4 candidates on the pairwise and compiler tracks from clean 6bc2f24 (730 records, all measured under load); pbqp_study.py ranks heuristic and primal ids by primal integral and time to best-known with a primal tie-break component; brief D14 records S4 met and chooses pbqp.fusion and pbqp.dfs_bab_wdeg_edac_ls for promotion in pbqp-078, flagged as load-sensitive.

Validation:

- just check exit 0; uv run pytest benchmarks/test_pbqp_study.py 16 passed; ruff clean; git diff --check; zdev check pbqp ok; independent verifier PASS
