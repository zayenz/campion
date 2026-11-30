+++
schema_version = 1
id = "clustering-023"
key = "agreement-metrics"
area = "clustering"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Compare labellings by ARI and NMI

## Outcome

`campion-clustering` computes the adjusted Rand index exactly and normalised mutual information in `f64` for two label vectors, ready for `campion-network` to reuse.

## Context

The user decided on 2026-11-30 that `campion-clustering` owns these metrics and `campion-network` reuses them ("Agreement metrics" in the [brief](../brief.md)); `network-009` waits on this task. Both take two label vectors of equal length, with labels as arbitrary non-negative integers (block or cluster ids need not be contiguous). ARI is an exact rational from pair counts (contingency table, `i128` sums), with an `f64` convenience; NMI is `f64`, computed in a fixed order from exact counts. State the NMI normalisation on the documentation page (arithmetic mean of the entropies, as scikit-learn's default, unless there is a reason to differ) and the values for the degenerate cases: a single cluster on either side, and identical labellings. Keep the API free of clustering-specific types so a graph partition can use it directly.

## Boundaries

- No runner adapter, registry entry or command: these are building blocks.
- Benchmark reporting is `clustering-024`.

## Done when

- [ ] ARI agrees exactly, and NMI within rounding, with oracles written from the definitions on generated labellings.
- [ ] Identical labellings score 1, renumbering clusters on either side changes neither value, and the degenerate cases return the documented values.
- [ ] Labellings of different lengths give a typed error.

## Validation

- Run `just rust`.
