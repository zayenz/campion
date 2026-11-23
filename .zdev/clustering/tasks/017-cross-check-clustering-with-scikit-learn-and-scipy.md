+++
schema_version = 1
id = "clustering-017"
key = "crosscheck"
area = "clustering"
status = "done"
afk = true
blocked_by = ["clustering-004", "clustering-006", "clustering-015", "clustering-016"]
+++
# Cross-check clustering with scikit-learn and SciPy

## Outcome

`just crosscheck` compares Lloyd, Hamerly, mini-batch, DBSCAN and linkage with scikit-learn and SciPy on generated instances.

## Context

Read "Cross-checks" in the [brief](../brief.md). Extend `benchmarks/crosscheck.py` and add `scikit-learn` to the `crosscheck` group in `pyproject.toml`, keeping `uv.lock` tracked. Lloyd and Hamerly use the same fixed initial centroids as scikit-learn's `KMeans(init=centroids, n_init=1, algorithm="lloyd")` with a common iteration budget; pass fixed centroids to the command through an option if it has none. Require matching partitions and corresponding centroids on converged fixtures without assignment ties or empty clusters, with stated dtype-specific tolerances; Campion's tie and empty-cluster rules are tested in Rust, not here. Run both mini-batch implementations under documented budgets, check their outputs independently, and report each SSE relative to Lloyd's, without requiring identical trajectories. For DBSCAN, compare core components up to renumbering, and check both outputs' border and noise assignments against the definitions in the script. For linkage, compare heights with SciPy on tie-free fixtures; tied inputs can legitimately change later heights, so validate those independently.

## Done when

- [x] `just crosscheck` runs the clustering comparisons and fails on a planted mismatch, shown once while developing.
- [x] The comparisons cover at least three documented generated instances each for Lloyd, Hamerly, both mini-batch implementations, DBSCAN and each of the four linkage methods, including DBSCAN cases at exactly `eps` and where self-counting changes core status.

## Validation

- Run `just crosscheck`.

## Result

Added --initial-centres for Lloyd and Hamerly (validated Centres type, solve_from, runner initial_centres) and a clustering crosscheck script comparing k-means, mini-batch, DBSCAN and linkage against scikit-learn, SciPy and definitions.

Validation:

- just crosscheck passed with 0 mismatches (141 clustering checks)
- just rust steps passed: fmt check, workspace Clippy -D warnings, workspace tests, doctests, experimental clustering Clippy and tests, cargo doc -D warnings
- ruff check and format check pass on benchmark scripts; git diff --check clean
