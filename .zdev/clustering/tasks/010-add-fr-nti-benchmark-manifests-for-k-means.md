+++
schema_version = 1
id = "clustering-010"
key = "fraenti"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-004"]
+++
# Add Fränti benchmark manifests for k-means

## Outcome

Manifests run Lloyd and Hamerly on Fränti's clustering basic benchmark with known values whose source each manifest names.

## Context

Read "Benchmarks" in the [brief](../brief.md); the best known SSE values there are unverified. Fränti's sets (S1–S4, A1–A3, Unbalance, Birch1–2, DIM032 and others) and their ground-truth centroids are at https://cs.uef.fi/sipu/datasets/; Fränti and Sieranoja, "K-means properties on six clustering benchmark datasets" (Applied Intelligence 48, 2018), reports values. Record a published value as `best_bound` only when the paper or dataset page states it. Otherwise use the partition SSE of the partition that the ground-truth centroids induce, recomputed by the checker, which is a valid `best_bound` because it is a real solution. Each entry's `options` set k to the set's stated number of clusters. Keep the files fetched, never committed; check the dataset licence and say on the page if it limits redistribution.

## Boundaries

- No new algorithm code; reader fixes the files need are in scope.

## Done when

- [x] `benchmarks/clustering-fraenti-lloyd.toml` and `benchmarks/clustering-fraenti-hamerly.toml` list at least eight sets with checksums, URLs, k and known values, and their headers name each value's source.
- [x] Both manifests run through `campion-bench` with no contradiction.

## Validation

- Run `just bench` on both manifests; a dirty-checkout warning is expected.
- Run `just rust`.

## Result

Added benchmark manifests for the Fränti clustering sets (S1-S4, A1-A3, Unbalance, Birch1, Birch2, DIM032, DIM064) for Lloyd and Hamerly, with best bounds from ground-truth-centroid SSE, and documented them on the algorithm pages

Validation:

- just bench on both manifests: 12 records each, no contradictions; Hamerly costs equal Lloyd's
- Independent numpy recheck of all 12 best_bound values against ground-truth centroids
- just rust passed
- git diff --check clean
