+++
schema_version = 1
id = "clustering-024"
key = "ground-truth-agreement"
area = "clustering"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["clustering-023"]
+++
# Report agreement with ground-truth labels in clustering benchmarks

## Outcome

A clustering benchmark run on an instance with ground-truth labels records ARI and NMI against those labels.

## Context

Fränti's clustering benchmark sets ship ground-truth partitions, and the brief's "Agreement metrics" asks clustering benchmarks to report agreement with them. Ground truth comes from the source, like the points files: `benchmarks/clustering-fraenti-lloyd.toml` (header comment) fetches Fränti's centroid files (`s1-cb.txt`, `a1-ga-cb.txt`, `unbalance-gt.txt`, `b1-gt.txt`) into `target/bench-cache` with a sha256 check and never commits them, because the site states no licence. Derive the ground-truth partition from them by nearest centroid, as that manifest already does for its known values, or read Fränti's own partition files if a set has them; do not require the brief's 0-based label format for Fränti data. Find how a manifest instance can name its ground truth, following "Benchmarking" in `docs/architecture.md`, and how a family adds fields to its run records without changing the shared schema for other families; record ARI and NMI only when labels are present. Name the ground truth in the Fränti manifests that have it; the files stay fetched, not committed.

## Boundaries

- Reporting only: agreement does not change any recorded cost or the solver's result.

## Done when

- [x] A manifest instance with a ground-truth file yields run records with ARI and NMI against it; one without gives records without them.
- [x] Ground truth that does not match the instance (a partition of the wrong length, or centroids of the wrong dimension) is reported as an error naming the instance.
- [x] At least one Fränti manifest names its ground truth, nothing new is committed under `benchmarks/` but manifest text, and a bench run shows the values.

## Validation

- Run `just rust`.
- Run a Fränti manifest with `campion-bench` and show the recorded agreement.

## Result

Clustering bench records carry an agreement {ari, nmi} key against ground truth where a manifest entry names it; misfitting ground truth is a BenchError::GroundTruth before the first solve; the Fränti Lloyd and Hamerly manifests pin centroid files for Unbalance, Birch1 and Birch2; labels are read through an Iris spec.

Validation:

- just rust: fmt check and workspace clippy passed; cargo test --workspace hit the tool time limit under heavy load with no failures
- cargo test -p campion-clustering -p campion-bench passed, plus clippy and tests with clustering-experimental and cargo doc -D warnings
- cargo run --release -p campion-bench on the s1 and unbalance entries: unbalance agreement ari 1.0 nmi 1.0, s1 has no agreement key, no contradictions
