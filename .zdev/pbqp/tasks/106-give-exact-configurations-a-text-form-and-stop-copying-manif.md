+++
schema_version = 1
id = "pbqp-106"
key = "config-text-form"
area = "pbqp"
status = "open"
complexity = "advanced"
priority = "normal"
slice = "exact"
blocked_by = ["structure-016"]
+++
# Give exact configurations a text form and stop copying manifests

## Outcome

An exact-solver configuration is written and parsed as text, `campion-bench` can run a manifest with a solver named on the command line, and the per-configuration manifest copies are gone.

## Context

D6 and D12 in `brief.md` promise a text form "so experiments need no rebuild and no enum per experiment"; it does not exist. A benchmark id costs about five edits today: a `Config` const and an `id()` arm in `crates/campion-pbqp/src/exact.rs`, a mirrored const in `src/runner.rs`, a match arm in `crates/campion-bench/src/main.rs`, and one manifest copy per configuration and track. Seventeen `benchmarks/pbqp-compiler*.toml`, `pbqp-gap*`, `pbqp-dfs-bab*` and `pbqp-mid*` files copy four base manifests and differ only in their `solver` line and carry "keep it in step" comments, while `benchmarks/pbqp_study.py` already rewrites that line into derived manifests. At least six more ids are planned (DEE, VAC, the clique bound, the portfolio). ADR 0009 says a manifest names its one solver. Allowing an override amends that decision, so the task is attended: get the user's agreement to the amendment before deleting copies. `pbqp-compiler-rn-llvm.toml` names a heuristic id, which the override covers and the text form does not. Eighteen open tasks ask for runs "on the new manifests"; the brief's Evaluation section must tell them to use the override instead. `pbqp-062` and `pbqp-063` touch the same ids and may land first; build on what they leave. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- No named id changes its behaviour.
- Preview ids in `algorithms.toml` keep their names.

## Done when

- [ ] `exact::Config` round-trips through a documented text form, and the runner and `campion-bench` accept that form wherever they accept a named id.
- [ ] `campion-bench --solver <id-or-text>` runs a manifest with that solver and records it in each result line.
- [ ] Each track has one manifest; the copies that differed only in `solver` are deleted, and `pbqp_study.py`, the `justfile` and the documentation pages name the surviving manifests.
- [ ] Each named id gives the same node counts as before on `benchmarks/pbqp-gap.toml`.
- [ ] ADR 0009 describes the override.
- [ ] "Evaluation" in `brief.md` says a configuration runs on a track through `--solver`, not through a manifest copy.

## Validation

- Run `just check`.
- Run the gap manifest before and after and compare node counts.
