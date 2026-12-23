+++
schema_version = 1
id = "clustering-028"
key = "tiled-assignment-kernel"
area = "clustering"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["clustering-027"]
+++
# Benchmark tiled centroid comparisons in the k-means assignment kernel

## Outcome

The k-means assignment kernel is benchmarked with tiled centroid comparisons that keep every result bit-identical, and the tiling is kept only if it is measurably faster.

## Context

`docs/algorithms/clustering-e-means.md` ("Recommendation on promotion") found Campion's e-means 5 to 11 times slower than Faiss's on the same settings because of the assignment kernel, not the algorithm; a faster kernel also speeds up Lloyd and Hamerly. The kernel is `assign_chunk` and `nearest_centroid` in `crates/campion-clustering/src/kmeans/kernel.rs` (around lines 110–145): per point, it scans every centroid and keeps the nearest, with the previous label winning ties, over fixed chunks of `CHUNK_POINTS = 1024` points whose sums combine in chunk order.

Tile the comparison over blocks of points and centroids for cache reuse while keeping the per-distance arithmetic, the tie rule and the 1,024-point reductions, so results stay bit-identical in serial and parallel builds. Measure with the divan bench in `crates/campion-clustering/benches/assignment.rs` and a release CLI run on a SIFT or DEEP subset at k = 4096. A norm-and-dot-product (BLAS-style) assignment changes rounding and ties near coincident points; it is a separate opt-in experiment with its own accuracy checks, never a silent substitute, and never inside Hamerly's widened-bound path. Elkan and Yinyang bounds stay out until pruning counters show their memory pays.

## Boundaries

- Results stay bit-identical to the current kernel in serial and parallel builds.
- No BLAS-style assignment in this task.

## Done when

- [x] Tests show identical labels, centroids and SSE to the current kernel in `f32` and `f64`, serial and parallel.
- [x] A documentation section reports kernel times before and after on a stated workload, and the tiling stays only if it is faster.

## Validation

- `just rust`
- `cargo test -p campion-clustering --features parallel --locked`

## Result

The k-means assignment kernel compares points with centroids in tiles of 32 KiB and blocks of 8, with bit-identical results. Serial passes with k of 1024 or 4096 and d of 16 or 128 take 0.18 to 0.46 of the earlier time and the SIFT run at k = 4096 takes 0.21. Three cells at k = 2 are slower and exceeded the limit fixed before measuring; the coordinator kept the kernel for the gains at larger k, and the Lloyd page says so.

Validation:

- independent verifier PASS after two documentation corrections: 2,856 public-API runs and 7,776 kernel comparisons identical to the old kernel; every published ratio recomputed from the logs
- just rust on ceeaa046: exit 0
- campion-clustering tests with all features and with parallel, and clippy, on 5fd55a40: passed
