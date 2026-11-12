+++
schema_version = 1
id = "clustering-006"
key = "minibatch"
area = "clustering"
status = "open"
afk = true
blocked_by = ["clustering-003"]
+++
# Add Sculley's mini-batch k-means

## Outcome

`clustering.minibatch` runs mini-batch k-means with per-centre step 1/count, a fixed batch size and an iteration cap, from the library, the command and a manifest.

## Context

Read the mini-batch item and "Labels for stochastic methods" in the [brief](../brief.md), and Sculley, "Web-scale k-means clustering" (WWW 2010), Algorithm 1. Batches are drawn with the crate's seeded generator, and assignment uses the shared kernel. Labels come from a final full assignment pass to the trained centroids; the reported cost is the partition SSE of those labels with recomputed means, and the result names the trained centroids apart from the means. Batch size and iteration cap are options of the command and of manifest entries.

## Done when

- [ ] A hand-computed batch verifies the 1/count updates, and results are deterministic for a seed and accepted by the checker.
- [ ] On a fixed, documented corpus of generated Gaussian mixtures, a regression test records seeds, seeding, batch size, iteration budget and SSE relative to Lloyd's, and the page reports these as measured evidence, not a guarantee.
- [ ] An iteration cap and an already-expired time limit each return a checker-accepted `Feasible` clustering with every point labelled. The library result and CLI/bench record report completed training batches and rows separately from the final full assignment pass, which does not consume the training budget.
- [ ] `benchmarks/clustering-minibatch.toml` runs with no contradiction, the page exists and the registry test passes.

## Validation

- Run `just rust`.
