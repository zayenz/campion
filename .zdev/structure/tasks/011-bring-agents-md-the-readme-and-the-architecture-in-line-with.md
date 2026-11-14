+++
schema_version = 1
id = "structure-011"
key = "docs-refresh"
area = "structure"
status = "done"
complexity = "routine"
afk = true
priority = "high"
blocked_by = []
+++
# Bring AGENTS.md, the README and the architecture in line with the code

## Outcome

`AGENTS.md`, `README.md` and `docs/architecture.md` describe the workspace as it is.

## Context

`AGENTS.md` says the workspace "is still a skeleton" with placeholder APIs and names only the PBQP plan; every agent reads it first. The crate table in `docs/architecture.md` marks `campion-flow`, `campion-project-scheduling` and `campion-stable-matching` "(planned)" although the crates exist, its repository layout omits them, its layout line for `benchmarks/` says "recorded results" although results stay out of the repository, and its Follow-ups section lists the prebuilt archive that `structure-010` built. The README's preview list names one PBQP solver although `algorithms.toml` has six, and its layout omits `campion-stable-matching`. Compare each statement with `Cargo.toml`, `ls crates` and `algorithms.toml`. Keep `(planned)` only for crates that do not exist yet. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Documentation only. Change no decision; where a document and the code disagree on a decision rather than a fact, report it instead of choosing.

## Done when

- [x] `AGENTS.md` describes the current crates and points to `zdev status` for the areas instead of naming one plan.
- [x] Every crate under `crates/` and `bindings/` appears in the architecture's crate table and repository layout, and no existing crate is marked planned.
- [x] The architecture's Follow-ups and Build order sections state nothing as future that `git log` shows as done.
- [x] A new `docs/algorithms/README.md` indexes every page by family, and the README links to it instead of listing preview algorithms by hand.

## Validation

- Run `git diff --check`.

## Result

Brought AGENTS.md, README.md and docs/architecture.md in line with the crates that now exist, removed the stale follow-ups, and added docs/algorithms/README.md indexing all 49 algorithm pages by family

Validation:

- git diff --check exited 0
- Independent verification passed against snapshot Wb5e7ccc80d788602
