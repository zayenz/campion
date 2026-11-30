+++
schema_version = 1
id = "clustering-021"
key = "agreement-metrics-home"
area = "clustering"
status = "done"
complexity = "routine"
priority = "normal"
blocked_by = []
+++
# Decide where ARI and NMI live

## Outcome

The brief records which crate owns the adjusted Rand index and normalised mutual information, and the tasks that build or use them say so.

## Context

"Open questions" in the [brief](../brief.md) notes that `network-009` plans ARI and NMI inside `campion-network` on graph partitions, although they depend only on two label vectors and clustering benchmarks need them against ground-truth labels. The brief suggests `campion-clustering` owns them and `campion-network` reuses them, which adds a family-to-family dependency the architecture allows for related problems. It changes another area's task, so the user decides. `network-009` waits on this task. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The brief's open question is replaced by the user's decision.
- [x] `network-009` names the owning crate, and a clustering task is imported if the user wants agreement with ground-truth labels reported.

## Validation

- Run `zdev check --format json`.

## Result

User decision 2026-11-30: campion-clustering owns ARI (exact) and NMI (f64) over two label vectors, and campion-network reuses them. The clustering brief records it under Agreement metrics; network-009 names campion-clustering and waits on clustering-023, and the network brief agrees. Imported clustering-023 (the metrics) and clustering-024 (reporting agreement with ground truth in clustering benchmarks, using fetched Fränti ground truth).

Validation:

- zdev check ok; git diff --check clean; independent verifier: one finding on clustering-024's ground-truth source, fixed (fetched centroid files, never committed).
