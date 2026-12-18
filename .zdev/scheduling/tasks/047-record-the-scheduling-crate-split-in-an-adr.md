+++
schema_version = 1
id = "scheduling-047"
key = "scheduling-adr"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Record the scheduling crate split in an ADR

## Outcome

A short ADR records why scheduling is three crates split by model shape and where the line to vallmo runs, before `campion-shop-scheduling` (`scheduling-031`) adds the third crate.

## Context

The roadmap's stage SC0 (`.zdev/_notes/roadmap-2026-11.md`, section 6) asked for this ADR and no task created it. The decision exists only in the "Crates" and "The vallmo boundary" bullets under "Boundaries and non-goals" of the [brief](../brief.md) and in "Relation to vallmo" of `docs/architecture.md`; ADR 0001's "one crate per problem class" is read there as one crate per model shape. State the vallmo line as ADR 0011, amended on 2026-12-09, draws it: a family solver may propagate and search internally for its own problem class (Carlier's branch and bound is the scheduling example) and keeps that machinery private; vallmo owns domain literals, edge-finding, not-first/not-last, Θ-Λ filtering, host propagation scheduling and any general propagation or search API. Campion owns earliest-completion envelopes, Ω, interval energy and fixed-instance searches. Also record the shared-crate rule: no shared resource crate until two families actually share code. The brief's "Boundaries and non-goals" and "Terms and settled decisions" hold the current wording. It is ADR 0016 (0015 is the parallelism ADR of the structure area) unless another area has taken that number by then; add it to `docs/adr/README.md`. `scheduling-031` waits for this task, so keep it short. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Record the settled decision; change nothing in it.

## Done when

- [x] The ADR states the three crates, the model shape each holds, the alternatives the brief rejected, the shared-crate rule and the vallmo boundary as amended in ADR 0011, and `docs/adr/README.md` lists it.

## Validation

- Run `git diff --check`.

## Result

Recorded ADR 0016: scheduling crates split by model shape (machine-scheduling, shop-scheduling, resource-scheduling), with rejected alternatives, the shared-crate rule and the vallmo boundary from ADR 0011's amendment; indexed in docs/adr/README.md.

Validation:

- git diff --check exited 0
- Independent verification passed against snapshot W3b1883b5d74f4929
