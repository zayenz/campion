+++
schema_version = 1
id = "pbqp-088"
key = "components-question"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "search"
blocked_by = ["pbqp-053", "pbqp-078"]
+++
# Measure whether reductions fragment the graph during search

## Outcome

How often and how deep the live graph splits into independent components during search is measured on both tracks, and the brief records whether component decomposition is worth building, with a proposed task if so.

## Context

D14 in `brief.md` lists component decomposition for S5b only if reductions fragment the graph; [propagation-and-bounds.md](../background/propagation-and-bounds.md) §4 says to solve components independently and sum their bounds, and that decision paths must be able to represent AND-splits. Measure with the default configuration on the pairwise and compiler tracks. Read the [search slice](../slices/search.md).

## Boundaries

- Measurement only; instrumentation that stays in the tree must cost nothing when unobserved.

## Done when

- [ ] The record gives, per instance class, the share of search nodes whose live graph has two or more non-trivial components, and their sizes.
- [ ] `brief.md` records the decision on component decomposition, and the task result proposes the implementation task if it is worth building.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
