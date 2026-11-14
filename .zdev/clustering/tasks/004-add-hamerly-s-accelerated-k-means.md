+++
schema_version = 1
id = "clustering-004"
key = "hamerly"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-003"]
+++
# Add Hamerly's accelerated k-means

## Outcome

`clustering.hamerly` gives the same iterates as Lloyd with fewer distance computations, from the library, the command and a manifest.

## Context

Read the k-means items in the [brief](../brief.md). Hamerly (SDM 2010) keeps one upper and one lower bound per point and the half-distance from each centre to its nearest other centre. It must reproduce Lloyd's iterates, including the empty-cluster rule, so share Lloyd's update code and the assignment kernel rather than copying them. Floating-point bounds can differ from exact ones by rounding; if a near-tie could flip an assignment, recompute instead of trusting the bound. Add it to `campion clustering kmeans` as an algorithm option, with a manifest, page and registry entry like Lloyd's.

## Done when

- [x] On generated instances in `f32` and `f64`, Hamerly's labels and centroids equal Lloyd's after every iteration from the same seeding.
- [x] A counter shows Hamerly computing fewer point-centre distances than Lloyd on a Gaussian mixture with k at least 16.
- [x] An iteration cap and an already-expired time limit each return a checker-accepted `Feasible` clustering.
- [x] `benchmarks/clustering-hamerly.toml` runs with no contradiction, the page exists and the registry test passes.

## Validation

- Run `just rust`.

## Result

Added Hamerly's accelerated k-means, sharing Lloyd's iteration loop through an assignment step, with the command line, bench adapter, manifest, algorithm page and registry entry.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests, rustdoc -D warnings)
- git diff --check clean
- Independent verification passed against snapshot W695c00fc066197e1
