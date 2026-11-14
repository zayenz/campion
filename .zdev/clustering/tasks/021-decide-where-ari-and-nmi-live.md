+++
schema_version = 1
id = "clustering-021"
key = "agreement-metrics-home"
area = "clustering"
status = "open"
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

- [ ] The brief's open question is replaced by the user's decision.
- [ ] `network-009` names the owning crate, and a clustering task is imported if the user wants agreement with ground-truth labels reported.

## Validation

- Run `zdev check --format json`.
