+++
schema_version = 1
id = "clustering-029"
key = "e-means-preview-decision"
area = "clustering"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Decide whether to promote e-means to preview on the 100,000-point evidence

Decided by the user on 2026-12-29: promote e-means to preview for the measured regime. What remains is the promotion itself, which needs no further answer.

## Outcome

The owner has decided whether e-means becomes a preview algorithm for the measured regime, the brief records the decision, and, if promoted, e-means has left `experimental::` with its registry entry at preview and its documentation stating the limits of the evidence.

## Context

`clustering-011` measured e-means at n = 100,000 and k = 4096 on SIFT and DEEP and left promotion to the owner (`docs/algorithms/clustering-e-means.md`, around lines 311–336 and 383–395). It reaches Lloyd@25's median training SSE at T = 2.5 on SIFT and T = 2 on DEEP, which is 3.5 and 3 assignment passes including the final one against Lloyd@25's 25; its held-out SSE is below Lloyd@25's from T = 2 on; it agrees with Faiss's `NumpyEmeans` within the seed spread. The limits: only n = 100,000 was measured, the seconds come from a heavily loaded machine, and Faiss is 5 to 11 times faster. The external review of 2026-12-12 judged that this supports a preview decision for the stated regime, and that a million-point grid should not be the next gate.

The brief says e-means lives in `experimental::` behind the `experimental` feature and that a later decision promotes it. Preview requires a CLI path (it has one), recorded benchmark results (`benchmarks/clustering-e-means.toml`) and a documentation page; ADR 0006 keeps `experimental::` for speculative work, so promotion moves the module to `campion_clustering::e_means`.

## Boundaries

- Ask the owner before changing maturity; do not promote without the decision.
- No new measurements unless the owner asks for them.

## Done when

- [ ] The owner's decision is recorded in the clustering brief.
- [ ] If promoted: e-means lives at its public module path, its `algorithms.toml` entry is at preview, and its documentation states the measured regime and limits; if not, the brief names what evidence would change the decision.

## Validation

- `just check` if promoted; otherwise `git diff --check`.
