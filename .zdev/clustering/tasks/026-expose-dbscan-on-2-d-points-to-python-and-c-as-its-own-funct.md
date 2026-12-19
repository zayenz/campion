+++
schema_version = 1
id = "clustering-026"
key = "dbscan-plane-bindings"
area = "clustering"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["clustering-025"]
+++
# Expose DBSCAN on 2-D points to Python and C++ as its own function

## Outcome

Python and C++ callers run DBSCAN on 2-D points through a separate `dbscan_plane(points, eps, min_points)` entry point that uses the R-tree path, without building a dissimilarity matrix.

## Context

`campion_clustering::dbscan::solve_plane` with `PlaneInstance` (`crates/campion-clustering/src/dbscan/plane.rs`) labels 2-D points through `campion-geometry`'s R-tree and gives the labels the matrix path gives over Euclidean distances computed in `f64`. `docs/algorithms/clustering-dbscan.md` (around lines 273–290) reports 550,000 points in 7.43 s; a full `f64` matrix of that size would take about 2.42 TB. The bindings expose only the matrix path (`bindings/python/src/clustering.rs`, `bindings/cpp/src/clustering.rs`). Both are covered by the preview `clustering.dbscan` registry entry.

A 2 × 2 array could be two points or a square matrix, so the plane path is a distinct function, never chosen by shape. In Python, take points as an (n, 2) `float32` or `float64` NumPy array without copying, as the k-means bindings do. In C++, add the function to the Diplomat bridge and regenerate the headers with `just ffi-generate`. Preserve the plane instance's coordinate validation (zero or magnitude between 2⁻⁴⁸⁰ and 2⁴⁸⁰), its rounded-square-root equivalence with the matrix path, border semantics and input order of labels.

## Boundaries

- No change to the Rust plane algorithm.
- Do not add a points path to the matrix `dbscan` functions.

## Done when

- [x] Python `dbscan_plane` and the C++ equivalent return the labels of the matrix path on the same points in a test each, and reject a points array that is not two-dimensional with two columns.
- [x] The Python stub, docstrings, generated C++ headers and `docs/algorithms/clustering-dbscan.md` describe the new entry point.

## Validation

- `just check`

## Result

Python and C++ gain a separate dbscan_plane function that runs the R-tree plane path (PlaneInstance, solve_plane) on (n, 2) float32/float64 points without building a matrix, chosen by name; Python reads in place and solves without the GIL; C++ adds NotPlanar and CoordinateOutOfRange error codes; tests agree with the matrix dbscan; stubs, generated headers and the DBSCAN page are updated.

Validation:

- just rust, just python, just cpp (implementer); just ffi-check, just python, just cpp, git diff --check (verifier); independent verifier PASS.
