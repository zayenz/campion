+++
schema_version = 1
id = "clustering-028"
key = "tiled-assignment-kernel"
area = "clustering"
status = "open"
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

- [ ] Tests show identical labels, centroids and SSE to the current kernel in `f32` and `f64`, serial and parallel.
- [ ] A documentation section reports kernel times before and after on a stated workload, and the tiling stays only if it is faster.

## Validation

- `just rust`
- `cargo test -p campion-clustering --features parallel --locked`
