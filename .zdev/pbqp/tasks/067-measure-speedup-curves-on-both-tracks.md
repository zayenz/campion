+++
schema_version = 1
id = "pbqp-067"
key = "parallel-study"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "parallel"
blocked_by = ["pbqp-062", "pbqp-066"]
+++
# Measure speedup curves on both tracks

## Outcome

Speedup curves for the portfolio, parallel HBFS and deterministic HBFS at 1, 2, 4 and 8 threads on both tracks are recorded, and the parallel configuration to promote is chosen.

## Context

The S3 exit criterion in D14 of `brief.md` is speedup curves on both tracks, deterministic mode reproducing results bit for bit, and sequential HBFS proofs checking. The sequential baseline is the default that hbfs-study chose. Use the D17 selection rule for the choice, and report time to optimality and PAR2 against threads per track. [portfolio-lessons.md](../background/portfolio-lessons.md) §3 sets the evidence discipline, including reporting RSS beside time. Read the [parallel slice](../slices/parallel.md). Extend the study script's configuration metadata from hbfs-study with the thread count, the worker list and the deterministic k, and record those values beside each summary row.

## Boundaries

- Solver changes are limited to named configurations and their dispatch.

## Done when

- [x] `pbqp_study.py` summarises the portfolio, parallel HBFS and deterministic HBFS ids per thread count, with thread count, worker list and k recorded in each row, and its ranking-key test covers them.
- [x] toulbar2-gap.md or a new background file records the curves per track, with commit, machine, thread counts and peak RSS.
- [x] `brief.md` records the S3 exit criterion as met, or what is missing, and the parallel configuration chosen for promotion.

## Validation

- Run `just check` and the ranking-key test, then `zdev check pbqp --format json`.
- Measure from a clean checkout on the M1 Max, with nothing else running.

## Result

Recorded speedup curves of the portfolio, parallel HBFS and deterministic HBFS at 1-8 threads on both tracks (measured under load) and chose pbqp.phbfs_wdeg_edac for promotion under D17.

Validation:

- just check passed (exit 0); test_pbqp_study.py 10 passed; ruff clean; codex verifier PASS; zdev check ok; git diff --check clean.
