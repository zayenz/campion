+++
schema_version = 1
id = "clustering-018"
key = "promote"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-017", "clustering-005", "clustering-013", "clustering-014", "clustering-010"]
+++
# Promote the classic clustering algorithms to preview

## Outcome

Lloyd, Hamerly, mini-batch, one-dimensional k-means, FasterPAM, Gonzalez, DBSCAN, linkage and the oracle are preview algorithms with recorded results, and `campion-clustering` is published by default in the facade.

## Context

Read "Benchmarking" and "Maturity" in `docs/architecture.md` and "Placement and maturity" in the [brief](../brief.md), and see how `path-search-006` did this. Run each clustering manifest except e-means's from a clean checkout, writing output to `target/`, so that each line names a commit with `dirty` false. Results are evidence and are not committed. If a gate is not met, fix the gap or report it rather than lowering the gate. e-means stays experimental.

## Done when

- [x] A clean run of every promoted algorithm's manifests, including the oracle's, gives lines with `dirty` false and no contradiction.
- [x] Each promoted algorithm has a preview entry in `algorithms.toml`, its module is checked in `crates/campion/tests/registry.rs`, and the consistency test passes.
- [x] `campion-clustering` is in the facade's default features, `publish = false` is gone from its `Cargo.toml`, and each page states its measured figures and commit.

## Validation

- Run `just rust`.
- Run `zdev check clustering`.

## Result

Promoted the nine clustering solvers (lloyd, hamerly, kmeans_1d, minibatch, fasterpam, gonzalez, dbscan, linkage, brute_force) to preview, made campion-clustering publishable and a default facade feature, and recorded measured benchmark figures on each algorithm page.

Validation:

- just rust passed (fmt, clippy, tests, docs)
- zdev check clustering passed
- git diff --check clean
- benchmark runs at ef26b6a0 recorded clean, uncontradicted results matching the pages
