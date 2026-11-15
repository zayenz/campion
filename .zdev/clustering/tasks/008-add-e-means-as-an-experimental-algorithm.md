+++
schema_version = 1
id = "clustering-008"
key = "e-means"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
blocked_by = ["clustering-007"]
+++
# Add e-means as an experimental algorithm

## Outcome

`clustering.e_means` runs the e-means mini-batch method under `experimental::`, following Faiss's reference code, from the library, the command and a manifest.

## Context

Read [background/e-means.md](../background/e-means.md) completely before starting; it is the authoritative description of the update, schedule, scaling laws, revival and finalisation, and says where the paper and the code differ. Read "e-means", "Labels for stochastic methods", "Parallelism" and "Placement and maturity" in the [brief](../brief.md). Use the shared assignment kernel. The module lives in `campion_clustering::experimental` behind the `experimental` feature (see "Maturity" in `docs/architecture.md`). Expose a finite epoch budget T > 0 (fractional allowed), and optional explicit B > 0 and finite 0 < α₀ ≤ 1, rejecting other values with typed errors; without them the scaling laws choose. Preserve the reference training schedule, including the background file's rounding rules: fractional row counts round halves to even, and batch sizes round between neighbouring powers of two at their geometric midpoint, ties up. Labels come from a final full assignment pass to the finalised centroids, so every point has one even when T < 1 or a limit interrupts a pass. Seeding is the crate's, so results will not match Faiss bit for bit. No CLI or bench code enables an `experimental` feature today; add a `clustering-experimental` feature to `campion-cli` and `campion-bench` that turns on the crate's `experimental` feature, keep it out of their defaults, and make `just rust` build it so that the command and manifest are tested.

## Boundaries

- No slow-EMA finaliser, IVF or low-precision assignment.
- Stays experimental: no binding exposes it.

## Done when

- [x] Unit tests check the pass lengths for fractional T (including T < 1 and a budget whose rounded row count is zero), the step schedule at its first, middle and last batches, both batch laws with their rounding and caps, and the step law's clamp, each against values computed by hand from the background file. Include n = 5, T = 0.5 giving two training rows, and a raw batch-law value of 5.8 rounding to B = 8 before caps.
- [x] A constructed instance shows revival splitting a donor into the lowest-indexed unused cluster with the stated perturbation and halved counts, and revival is off for d ≤ 2.
- [x] The last-pass mean finaliser is tested on a constructed run, including an empty cluster keeping its EMA centroid; B = 0, α₀ outside (0, 1], non-finite parameters and T ≤ 0 are typed errors.
- [x] An already-expired time limit and an interruption during the closing pass return a checker-accepted `Feasible` clustering with every point labelled. The library result and CLI/bench record report the completed training rows and epochs separately from the final full assignment pass, including when no training batch completes.
- [x] On a fixed, documented Gaussian-mixture corpus with explicit B and α₀, results after 3 epochs pass the checker, and a regression test records their SSE relative to Lloyd@25 from the same initial centroids.
- [x] With explicit settings and the same seed, serial and parallel builds give identical labels, centroids and SSE, including revival and finalisation.
- [x] `benchmarks/clustering-e-means.toml` runs with no contradiction, the page states that the algorithm is experimental, and the registry test passes with an experimental entry citing the paper and Faiss's code.

## Validation

- Run `just rust`.

## Result

Add the experimental e-means streaming k-means solver (Douze et al. 2024) with pass and batch planning, EMA training with revival, a final assignment pass, CLI and bench support, manifest, docs page and algorithms.toml entry

Validation:

- just rust exited 0 (fmt, workspace clippy -D warnings, workspace tests, clustering-experimental clippy and tests for campion-cli and campion-bench, rustdoc -D warnings)
- Independent verification against snapshot W871fec21124ce5e8 passed with no findings
