+++
schema_version = 1
id = "clustering-027"
key = "lloyd-restarts-measurement"
area = "clustering"
status = "done"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Measure seeded best-of-r Lloyd restarts on the Fränti sets at equal assignment counts

## Outcome

`docs/algorithms/clustering-lloyd.md` reports, for each Fränti set, the median and best SSE of seeded best-of-r Lloyd restarts against single runs given the same total number of assignment passes, and recommends whether restarts belong in the library.

## Context

`docs/algorithms/clustering-lloyd.md` (around line 248) reports Lloyd stuck in a worse local optimum on seven Fränti sets, from 7% (S4) to 20% (S2) above the ground truth's SSE. Restarts with different seeds are the cheapest quality lever, and they can be measured outside the kernel: run Lloyd through the CLI or `campion-bench` with several seeds (`benchmarks/clustering-fraenti-lloyd.toml`) and pick the best partition SSE. Compare at equal work: the total number of assignment passes across the r restarts matches that of the single run it is compared with. Ground-truth centroid costs are feasible references, not optima. FasterPAM's results (18 of 40 pmed optima, 0.21% mean excess; `docs/algorithms/clustering-fasterpam.md`, around line 255) give less reason to change k-medoids now.

## Boundaries

- Measurement and documentation only; no library or kernel change.
- Results stay out of the repository; the page states the figures, commit and commands.

## Done when

- [x] The page gives, per Fränti set, median and best SSE over seeds for single runs and for best-of-r restarts at matched assignment passes, with the commit and commands.
- [x] It ends with a recommendation on adding a restart option to the k-means solvers.

## Validation

- `git diff --check`

## Result

docs/algorithms/clustering-lloyd.md gains a Restarts section measured on the Fränti sets (seeds 1-160, greedy k-means++, release build of 32725e0): a matched-work comparison (single runs capped at c, the nearest-rank 90th percentile of pass counts, against best-of-2 and best-of-4 with restarts capped at floor(c/r)), where restart medians are at or below single-run medians on all nine measured sets; a cost-of-quality view at r·c; actual pass use and reseeding cost reported; Unbalance, DIM032 and DIM064 excluded with the reason; recommendation to add a restart count, default 1, to the Lloyd and Hamerly options. Evidence in ~/projects/campion-evidence/campion/clustering-027/.

Validation:

- git diff --check; independent verifier recomputed all tables from the JSONL evidence; pass after one correction
