+++
schema_version = 1
id = "clustering-007"
key = "parallel"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-004", "clustering-006"]
+++
# Assign points in parallel behind a feature

## Outcome

With the `parallel` feature, the shared k-means assignment kernel runs on rayon for Lloyd, Hamerly and mini-batch, and gives bit-identical results to the serial build.

## Context

Read "Parallelism" in the [brief](../brief.md). `lloyd` established the fixed-size, chunk-order serial reduction; this task runs the same chunks on rayon. rayon is new to the workspace; add it as an optional dependency of `campion-clustering` only. Make sure `just rust` exercises the feature, as the crate's dev-dependency already does for `runner`. The CLI and `campion-bench` enable the feature.

## Boundaries

- Preserve the serial reduction order established by `lloyd`; parallel execution changes scheduling only, and no existing test's expected values change.

## Done when

- [x] Tests run Lloyd, Hamerly and mini-batch with the feature at 1 thread and at several threads and compare labels, centroids and SSE bit for bit with the serial kernel.
- [x] If `Dissimilarity` construction from points exists when this task lands, it runs on the kernel with the feature on, and a test compares serial and parallel construction bit for bit.
- [x] The feature is off by default, and `cargo check -p campion-clustering` passes with and without it.
- [x] A divan benchmark in `crates/campion-clustering/benches/` measures one assignment pass serial and parallel.

## Validation

- Run `just rust`.

## Result

Added an optional rayon 'parallel' feature to campion-clustering that splits Lloyd, Hamerly and mini-batch assignment into fixed chunks combined in chunk order, giving bit-identical results across thread counts; added a parallel determinism test and a serial-vs-parallel divan benchmark.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests including 4 new parallel tests, rustdoc -D warnings)
- cargo check -p campion-clustering passes with default features, --features parallel, and --no-default-features --features parallel
- Independent verification passed against snapshot W02c290cea9ee3473
