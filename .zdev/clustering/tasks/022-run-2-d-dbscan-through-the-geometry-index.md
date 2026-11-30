+++
schema_version = 1
id = "clustering-022"
key = "dbscan-geometry-index"
area = "clustering"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["structure-025"]
+++
# Run 2-D DBSCAN through the geometry index

## Outcome

DBSCAN accepts 2-D points directly and finds neighbours through `campion-geometry`'s radius query instead of an n×n matrix, giving the same clustering as the matrix version.

## Context

`crates/campion-clustering/src/dbscan.rs` takes a `Dissimilarity`, which limits it to tens of thousands of objects. The user decided on 2026-11-30 that 2-D DBSCAN uses the shared geometry index ("Boundaries" in the [brief](../brief.md)). Add a point-based instance for 2-D Euclidean points over the clustering coordinate types, backed by the R-tree from `structure-025`. The ε test must match the matrix version exactly: compare squared distances, and state how ε relates to the matrix path's distances. Reach it from the runner and the command line the way the existing DBSCAN adapter is reached, and add a manifest of 2-D sets larger than the matrix path can hold, following "Benchmarks" in the brief.

## Boundaries

- 2-D points only; higher dimensions keep the matrix path.

## Done when

- [ ] On generated 2-D point sets, the point-based and matrix-based DBSCAN give identical labels for several ε and min_points values.
- [ ] A 2-D set too large for an n×n matrix solves within its manifest's limits.
- [ ] The documentation page covers the point-based path.

## Validation

- Run `just rust`.
- Run `just crosscheck` if the manifest joins the cross-check.
