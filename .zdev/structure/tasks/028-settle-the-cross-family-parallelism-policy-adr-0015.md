+++
schema_version = 1
id = "structure-028"
key = "settle-parallelism-policy"
area = "structure"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Settle ADR 0015 by accepting both current parallel designs

## Outcome

ADR 0015 is settled: its shared invariants become workspace rules, and both existing designs are accepted, rayon with a caller-supplied pool for data-parallel work and scoped threads with an explicit worker count for searches. The ADR's open points are closed without code changes.

## Context

`docs/adr/0015-parallelism-policy.md` lists five open points because `campion-clustering` (an off-by-default `parallel` feature on rayon, bit-identical to serial) and `campion-pbqp` (always built, `std::thread::scope`, explicit `Inputs::threads`, a separate deterministic mode) differ. `docs/conventions.md` repeats them under "Open design points".

Decision, 2026-12-12 after the external review:

- Workspace rules for all parallel code: solver state that crosses a thread boundary is `Send`; random choices come from seeds per logical task or path; iteration is deterministic wherever output order matters (no dependence on `HashMap` order); a reproducible path exists and the selected mode is recorded.
- Both patterns are accepted. Rayon users run in the pool the caller supplies, and the library never configures a global pool. Scoped searches take an explicit worker count.
- Build-time opt-in and default determinism stay per family: clustering's feature-gated, bit-identical build and PBQP's run-time modes with a separate deterministic mode both conform. The rules do not require identical wall time or scheduler statistics across modes.
- Revisit when a third family adds parallel code that fits neither pattern. A parallel row loop in network analysis, for example, fits the rayon pattern and does not trigger a rewrite.

## Boundaries

- Documentation only: no change to clustering, PBQP or the bindings.
- Do not add rayon to PBQP or scoped threads to clustering.

## Done when

- [x] ADR 0015 records the decision above, closes its open points and keeps the revisit condition for a third family that fits neither pattern.
- [x] `docs/conventions.md` no longer lists the parallelism policy as an open design point and points to the ADR.

## Validation

- `git diff --check`

## Result

ADR 0015 records the 2026-12-12 decision: shared workspace rules (Send state, per-task seeding, deterministic iteration, a reproducible path with the selected mode recorded), rayon in a caller-supplied pool for data-parallel work and scoped threads with an explicit worker count for searches, each family choosing opt-in and default determinism; open points closed. docs/conventions.md points to the ADR from a Parallel code section.

Validation:

- git diff --check; independent verifier pass
