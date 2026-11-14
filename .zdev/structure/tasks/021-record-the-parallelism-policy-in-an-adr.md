+++
schema_version = 1
id = "structure-021"
key = "parallelism-adr"
area = "structure"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Record the parallelism policy in an ADR

## Outcome

An ADR states how Campion code may use threads.

## Context

Two areas made their own rules and no ADR covers the subject. "Parallelism" in `.zdev/clustering/brief.md` (user decision 2026-11-12) has a `parallel` rayon feature, off by default, with results bit for bit equal to the serial build. D12 and D18 in `.zdev/pbqp/brief.md` plan a portfolio and parallel HBFS with a deterministic mode. An embedded library must not own a global thread pool, and the architecture's embedding section promises deterministic results and no global state. It is ADR 0015; add it to `docs/adr/README.md`. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Record existing decisions only; decide nothing new.

## Done when

- [ ] The ADR records the rules both briefs share, and lists each point where they differ as an open point with both positions.
- [ ] `docs/adr/README.md` lists it.

## Validation

- Run `git diff --check`.
