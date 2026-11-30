+++
schema_version = 1
id = "pbqp-088"
key = "components-question"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-053", "pbqp-123"]
+++
# Measure how search fragments the graph for DDS

## Outcome

How often and how deep the live graph splits into independent components during search, what checking for components costs, and how a degree-first ordering changes both, are measured on the pairwise, compiler and generated layout tracks, and the decomposition-during-search note records the check policy and ordering that the DDS task should use.

## Context

The user decided on 2026-11-23 to build decomposition during search (DDS); this task is its measurement step, not a go/no-go gate. [decomposition-during-search.md](../background/decomposition-during-search.md) §3 gives the lessons it measures against: components of the live graph after each node's propagation fixpoint, a split only when at least two components have an undecided node, and incremental or rate-limited checking, since rebuilding the graph at every node ate much of the original prototype's gain. [propagation-and-bounds.md](../background/propagation-and-bounds.md) §4 says decision paths must be able to represent AND-splits. Measure with the default configuration and with the DDS paper's hybrid ordering, highest live degree first with dom/wdeg breaking ties; state how last conflict interacts with it. Breaking dom/wdeg ties by degree is a weaker Campion-specific variant and may be measured beside it. Use the study manifests of the pairwise and compiler tracks and pbqp-123's benchmarks/pbqp-layout.toml, on its runnable i64 entries (the feasible encoding at about 3,000 and 17,000 variables where it fits; report range refusals separately, since full-encoding large entries wait on i128). Use the manifests' 60 s limit, record configuration ids, settings, limits and machine-readable per-node results, and follow the brief's load rule. Count as search nodes those that reach a propagation fixpoint without failing; report failed nodes separately. Compare check cost on equal work (a node budget), not in timed runs. The note's §1 also gives the hypothesis to test: that below a hub decision the residual graph falls into several cyclic cores that RI does not remove. The second Loom report's components stay out of the repository. Read the [search slice](../slices/search.md).

## Boundaries

- Measurement only; instrumentation that stays in the tree must cost nothing when unobserved.

## Done when

- [x] The record gives, per instance class and for both orderings, the share of search nodes whose live graph has two or more components with an undecided node, the depth at which splits first appear, and the components' sizes.
- [x] The record gives the time of a from-scratch component check per node against the node's propagation time, and whether the kernel's change events make an incremental check practical.
- [x] decomposition-during-search.md records the recommended check policy (the paper's every-node baseline, a measured rate-limited policy, or incremental) and ordering for the DDS task, with the evidence and whether §1's hypothesis held.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`; run `just check` too if instrumentation or ordering code stays in the tree.

## Result

Measured component splits during search on the compiler, pairwise and layout tracks under the default and the DDS paper's hybrid ordering (with and without last conflict) and a weak variant; decomposition-during-search.md §6 records the results. Open compiler instances split at 63% of search nodes under the default (from depth 2, ~14 components), pairwise at under 1%; a from-scratch check costs ~10% of propagation on compiler at equal work. §1's hypothesis held on compiler (80% split below a hub). Recommendation for pbqp-132: check every stable node from scratch, keep the default ordering, and try both hybrids in a second DDS measurement. Instrumentation stays on branch pbqp-088-measure (333ecdd, cedd6cd, 700653f).

Validation:

- Verifier-3 PASS after verifier-1 (three wording fixes) and verifier-2 (one claim fix); verifiers recomputed the summaries from per-node records. git diff --check, zdev check pbqp. Measured under load (1-min 34-141). Evidence archived under campion-evidence/campion-pbqp-108/pbqp-088.
