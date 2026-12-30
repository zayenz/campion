+++
schema_version = 1
id = "pbqp-092"
key = "parallel-proof-merge"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-060", "pbqp-065", "pbqp-090", "pbqp-095", "pbqp-138"]
+++
# Research merging parallel VeriPB proofs

Parked: merging parallel proofs is hard to justify while sequential dfs-bab proofs take 22 times their solve to check (external review, 2026-12-12). Reconsider when pbqp-138 has cut or bounded sequential checking cost and pbqp-095 shows that parallel search, not the root bound, is what the hard track needs.

## Outcome

Whether per-worker proof fragments of parallel HBFS can be merged into one proof that VeriPB accepts is answered with a prototype, and the brief records the method or why it fails.

## Context

D19 in `brief.md` says no published method merges parallel VeriPB proofs and makes it S7 research. [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 (HBFS, CABS and parallel search) sketches one: fragments deriving ¬P per closed path, every `soli` first in decreasing cost order, renumbered ids or hint-free `rup`, extension variables namespaced per worker, fragments ordered children before parent. It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Investigation: the prototype may stay out of the tree; production proof mode stays sequential.

## Done when

- [x] A prototype merges fragments from parallel HBFS runs on brute-forceable fixtures and gap instances, and the record states which merged proofs VeriPB accepts.
- [x] primal-and-proofs.md and `brief.md` record the method or the obstacle, and the task result proposes the follow-up task if the method works.

## Validation

- Run `git diff --check` and `zdev check pbqp --format json`.

## Result

Yes, for finished solves: a prototype outside the tree merges the fragments of parallel HBFS workers into one proof. VeriPB 3.0.2 accepted all 30 merged proofs of the retained run at the solver's optimum, 14 with two or more workers in the derivation of the bound, among them example.wcsp with 777 nodes. Method, soundness argument, controls and limits are in primal-and-proofs.md; proof mode stays sequential. Proposed follow-up, not created: 'Log parallel HBFS proofs', experimental, low priority: write the root section and each introduction once, free the D of parked nodes, support stopped solves through the guard variable, lift the refusal for phbfs and dhbfs, and test in tests/veripb.rs. Merging does not shorten checking.

Validation:

- git diff --check
- zdev check pbqp --format json: ok
- Independent review: result confirmed by re-merging and re-checking all eight retained sets and by fresh runs; REWORK on five record statements, corrected
