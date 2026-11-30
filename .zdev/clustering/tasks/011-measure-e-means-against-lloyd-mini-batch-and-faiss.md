+++
schema_version = 1
id = "clustering-011"
key = "e-means-evidence"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["clustering-008", "clustering-009"]
+++
# Measure e-means against Lloyd, mini-batch and Faiss

## Outcome

A documentation page reports how many epochs and how much time e-means needs to reach Lloyd@25's SSE on SIFT and DEEP subsets, and how its SSE compares with Faiss's implementation, with a recommendation on promotion to preview.

## Context

Read "e-means evidence" and the cost definitions under "Arithmetic for k-means" in the [brief](../brief.md), and the "Reported results worth reproducing" section of [background/e-means.md](../background/e-means.md). Use SIFT1M base and query vectors (TEXMEX, `.fvecs`) and a DEEP file from big-ann-benchmarks (`.fbin`), fetched into the bench cache with checksums, and subsets through the `rows` option: at least n = 100,000 with k a power of two between 4√n and 32√n, and n = 1,000,000 if the parallel build makes it practical. Report nearest-final-centroid SSE on the training rows and on SIFT's query vectors as a held-out set, as medians over at least five seeds, for e-means at T = 1, 2, 3 and 5, Lloyd up to 25 iterations and mini-batch. The Faiss comparison runs `NumpyEmeans` from `faiss-cpu` through a new `emeans` dependency group in `pyproject.toml` and a `just crosscheck-emeans` recipe, with the same n, k, T, B and α₀. Compare median nearest-final-centroid SSE, evaluated independently on the same training and held-out rows for both implementations; never compare Faiss's moving-pass objective with Campion's partition SSE, and name each quantity where it is reported. Results are evidence and stay out of the repository; the page states the figures, the commit and the commands that reproduce them. Promotion itself is the user's decision after reading the page.

## Boundaries

- Does not change e-means's maturity or the algorithm, except to fix a defect the measurements expose, reported on the page.

## Done when

- [x] `docs/algorithms/clustering-e-means.md` states, for each dataset and size, the epochs and wall time e-means needs to match Lloyd@25's training SSE, the held-out SSE of each method, the seeds, the hardware and the commit.
- [x] `just crosscheck-emeans` runs Campion's and Faiss's e-means on the same subset and settings and reports both median nearest-final-centroid SSEs; the page states the tolerance it applies, justified by the seed-to-seed spread, and whether Campion's result is inside it.
- [x] The page ends with a recommendation on promotion that cites the measured figures.

## Validation

- Run `just crosscheck-emeans`.
- Run `just rust`.

## Result

Measured e-means against Lloyd and mini-batch k-means on SIFT and DEEP at n = 100,000, k = 4096, cross-checked it against Faiss NumpyEmeans with just crosscheck-emeans, and ended the page with a promotion recommendation left to the user.

Validation:

- just crosscheck-emeans exited 0 with all four Faiss comparisons inside tolerance; just rust passed; ruff format --check, ruff check and ty check passed on both new scripts; git diff --check is clean.
