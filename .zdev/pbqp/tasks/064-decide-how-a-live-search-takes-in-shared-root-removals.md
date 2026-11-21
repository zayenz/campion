+++
schema_version = 1
id = "pbqp-064"
key = "shared-removals-question"
area = "pbqp"
status = "done"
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

- [x] A prototype measures root removals shared between portfolio workers on the gap and compiler manifests, against the portfolio without sharing.
- [x] `brief.md` question 16 records the chosen mechanism, its guard handling and the measured effect, and the task result proposes the follow-up task or records why sharing removals is not worth building.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.

## Result

Answered open question 16: a live SearchState takes in a guarded root removal as a restriction queue imposed again after every undo and replay past it (M2); new root, fork and untrailed writes rejected. Guards cap later bounds; removals on eliminated nodes are skipped; DFS and Luby workers without dead-end elimination publish closed right-spine regions; HBFS dives publish nothing. Prototype on local branch probe/pbqp-064 (5870814): gap PAR2 -43% to -64% at 4 and 8 threads, compiler 26/30 in both modes at 4 threads with PAR2 about -4%, short compiler instances at 8 threads unchanged; the long 8-thread compiler instances could not meet the load rule and are left to pbqp-120. Follow-up pbqp-120 imported; pbqp-068 waits for it.

Validation:

- Probe tests 562 passed with sharing off and on, clippy clean, one-thread CELAR6-SUB1 171171 nodes, crosscheck with sharing 0 MISMATCH; 288 counted timing segments all with one-minute load 4.40-9.55 before and after from clean commit 5870814; git diff --check and zdev check ok; verifier PASS on snapshot Wd3845209091863c3.
