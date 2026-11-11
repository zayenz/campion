+++
schema_version = 1
id = "pbqp-064"
key = "shared-removals-question"
area = "pbqp"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
slice = "parallel"
blocked_by = ["pbqp-063"]
+++
# Decide how a live search takes in shared root removals

## Outcome

Open question 16 is answered with evidence: how a live `SearchState` adopts a guarded root removal learned by another worker without discarding its search, and whether sharing removals pays on both tracks.

## Context

Open question 16 in `brief.md` asks whether a removal is applied as a restriction at a checkpoint or replay boundary, or by forking, and says to decide in S3 with the first sharing worker, which is the portfolio. D12 requires shared items to state their authority, with guards from D17's cutoff and assumption scopes: a removal derived under UB u holds at every cutoff ≤ u. A live state accepts a tighter cutoff today but fixes its assumptions for its lifetime (`crates/campion-pbqp/src/search.rs`). [portfolio-lessons.md](../background/portfolio-lessons.md) §2 records that Gecode lost the benefit of sharing by rebuilding engines. Read the [parallel slice](../slices/parallel.md).

## Boundaries

- Investigation: a prototype may stay out of the tree, and the record says how to reproduce it.
- The answer and a proposed follow-up task are recorded; the implementation is that follow-up.

## Done when

- [ ] A prototype measures root removals shared between portfolio workers on the gap and compiler manifests, against the portfolio without sharing.
- [ ] `brief.md` question 16 records the chosen mechanism, its guard handling and the measured effect, and the task result proposes the follow-up task or records why sharing removals is not worth building.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.
