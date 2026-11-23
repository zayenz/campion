+++
schema_version = 1
id = "clustering-015"
key = "dbscan"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-012"]
+++
# Add DBSCAN

## Outcome

`clustering.dbscan` labels each object with a cluster or as noise from `eps` and `min_points` over a dissimilarity matrix, and an independent checker confirms the labelling from the definitions.

## Context

Read the "DBSCAN" and "Checkers" items in the [brief](../brief.md), and Ester et al., KDD 1996. Range queries scan a matrix row. Match scikit-learn's `DBSCAN` semantics, so that `crosscheck` can compare: check its documentation for whether the neighbourhood uses `≤ eps` and whether a point counts itself, and state both on the page. The checker accepts any valid border assignment. The recorded cost is the number of noise objects, a summary in the style of path-search's distance sum, and the record holds every label. The command `campion clustering dbscan` takes a points file, building the Euclidean matrix, or a pmed file.

## Done when

- [x] The checker accepts DBSCAN's output on generated Gaussian mixtures with uniform noise, and rejects a missing core point, a cluster split across a dense chain, a noise object within `eps` of a core point and a border object attached to a far core point.
- [x] Constructed instances cover all-noise, one cluster, a pair at exactly `eps`, a point whose core status depends on counting itself, and a border object within reach of two clusters.
- [x] `benchmarks/clustering-dbscan.toml` runs with no contradiction, the page exists and the registry test passes.

## Validation

- Run `just rust`.

## Result

Added DBSCAN with the scikit-learn traversal and neighbour rules, an independent checker of core components and border/noise labels, noise-count cost, CLI and runner support for pmed and points instances, a benchmark manifest and an experimental algorithms.toml entry.

Validation:

- just rust passed: fmt check, Clippy -D warnings on default and clustering-experimental builds, workspace and experimental tests, docs
- benchmarks/clustering-dbscan.toml runs with every entry passing the checker again
