+++
schema_version = 1
id = "clustering-007"
key = "parallel"
area = "clustering"
status = "open"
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

- [ ] Tests run Lloyd, Hamerly and mini-batch with the feature at 1 thread and at several threads and compare labels, centroids and SSE bit for bit with the serial kernel.
- [ ] If `Dissimilarity` construction from points exists when this task lands, it runs on the kernel with the feature on, and a test compares serial and parallel construction bit for bit.
- [ ] The feature is off by default, and `cargo check -p campion-clustering` passes with and without it.
- [ ] A divan benchmark in `crates/campion-clustering/benches/` measures one assignment pass serial and parallel.

## Validation

- Run `just rust`.
