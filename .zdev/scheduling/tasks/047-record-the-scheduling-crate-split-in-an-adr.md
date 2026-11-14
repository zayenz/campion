+++
schema_version = 1
id = "scheduling-047"
key = "scheduling-adr"
area = "scheduling"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Record the scheduling crate split in an ADR

## Outcome

An ADR records why scheduling is three crates split by model shape and where the line to vallmo runs.

## Context

The roadmap's stage SC0 (`.zdev/_notes/roadmap-2026-11.md`, section 6) asked for this ADR and no task created it. The decision exists only in the "Crates" and "The vallmo boundary" bullets under "Boundaries and non-goals" of the [brief](../brief.md) and in "Relation to vallmo" of `docs/architecture.md`; ADR 0001's "one crate per problem class" is read there as one crate per model shape. It is ADR 0016 (0015 is the parallelism ADR of the structure area); add it to `docs/adr/README.md`. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Record the settled decision; change nothing in it.

## Done when

- [ ] The ADR states the three crates, the model shape each holds, the alternatives the brief rejected and the vallmo boundary, and `docs/adr/README.md` lists it.

## Validation

- Run `git diff --check`.
