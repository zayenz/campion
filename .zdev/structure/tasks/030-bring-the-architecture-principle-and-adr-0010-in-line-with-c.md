+++
schema_version = 1
id = "structure-030"
key = "vallmo-boundary-docs"
area = "structure"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Bring the architecture principle and ADR 0010 in line with current practice

## Outcome

`docs/architecture.md` states the vallmo boundary as amended ADR 0011 draws it, and ADR 0010 describes the proof logging that exists, naming VeriPB 3.0.2 as the checker Campion exercises and CakePB as an untested route.

## Context

Commit 09eb9fc amended ADR 0011 only: Campion has no general constraint programming engine, but a family solver may propagate and search internally for its own problem class, as PBQP's soft arc consistency and branch and bound, the maximum-clique branch and bound and Carlier's algorithm do; a framework for general models belongs to vallmo. The principle "No constraint programming engine" in `docs/architecture.md` (lines 25–27) still says "Campion has no propagation framework or search-tree engine", which reads as forbidding those solvers.

ADR 0010 (`docs/adr/0010-veripb-proof-logging.md`) is written in the future tense ("`campion-proof` will provide OPB encoding helpers … built when the first family needs it") and says proofs are checked "with VeriPB or CakePB in tier 2 tests". `campion-proof` exists and the clique and PBQP families log proofs. The `justfile` pins `veripb_version := "3.0.2"` and its `veripb` and `proof-check` recipes run VeriPB only; nothing runs CakePB. `docs/architecture.md` ("Proofs and certificates", around line 215) says the format "has the formally verified checker CakePB", which is true of the format but not something Campion has tried.

The review that prompted this (2026-12-12) also lists what Campion may own and what stays in vallmo: residual SCCs, barriers, matching repair, Hall sets, earliest-completion envelopes, Ω and interval energy, difference-constraint paths, rational contradiction multipliers and a binary PBQP model with private moves and proofs stay in Campion; domain literals, pruning decisions and reasons, edge-finding, not-first/not-last and a general cost function network model stay in vallmo. The existing "Relation to vallmo" section in `docs/architecture.md` (around line 228) is the place for any of these examples that clarify the line.

## Boundaries

- Documentation only: `docs/architecture.md` and `docs/adr/0010-veripb-proof-logging.md`.
- Do not change ADR 0011, and do not move any solver.
- The scheduling brief's scope paragraph belongs to the scheduling area.

## Done when

- [x] The "No constraint programming engine" principle in `docs/architecture.md` says what amended ADR 0011 says: no general engine or framework for other code, with private propagation and search allowed inside a family's own solver.
- [x] ADR 0010 describes `campion-proof` and the families' `proof` features in the present tense, names VeriPB 3.0.2 as the checker the `veripb` and `proof-check` recipes run, and states that CakePB has not been tried.
- [x] The proofs section of `docs/architecture.md` no longer implies that Campion's proofs are checked by CakePB.

## Validation

- `git diff --check`

## Result

docs/architecture.md's no-engine principle now matches amended ADR 0011 (no general propagation or search engine for other code; family solvers may propagate and search internally; general models belong to vallmo); the proofs section and ADR 0010 say just veripb and just proof-check check proofs with VeriPB 3.0.2, name campion-proof and the proof features in campion-clique and campion-pbqp, and no longer present CakePB.

Validation:

- git diff --check; independent verifier pass
