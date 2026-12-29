+++
schema_version = 1
id = "pbqp-106"
key = "config-text-form"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "exact"
blocked_by = ["structure-016"]
+++
# Give exact configurations a text form and stop copying manifests

## Outcome

An exact-solver configuration is written and parsed as text, `campion-bench` runs a manifest with a solver named on the command line, and the PBQP manifests that differ only in their `solver` line are consolidated, one per distinct body.

## Context

D6 and D12 in `brief.md` promise a text form "so experiments need no rebuild and no enum per experiment". A portfolio has one (`crates/campion-pbqp/src/exact/portfolio/text.rs`), a single exact configuration does not. A benchmark id costs about five edits today: a `Config` const and its `NAMED` entry in `crates/campion-pbqp/src/exact.rs`, a mirrored case in `crates/campion-pbqp/src/runner.rs`, a match arm in `run_pbqp` in `crates/campion-bench/src/main.rs` (around lines 338–436), and a manifest copy per configuration and track.

Of the 100 `benchmarks/pbqp-*.toml` files, one (`pbqp-llvm-corpus.toml`) describes the LLVM corpus. Removing only the top-level `solver` from the other 99 leaves 22 distinct parsed bodies, even preserving key order; the three largest groups hold 21, 20 and 14 copies, so 77 bodies are redundant (counted 2026-12-12 by parsed equality, which ignores comments). This task comes before the S5b study, which runs every contender on every track (decided 2026-12-12 after the external review).

How to build it:

- Keep one required `solver` default in each manifest. An explicit `--solver` overrides it before options are checked, and the solver-family, input and cost-type compatibility checks still run before any fetch. Each result line records the effective solver and its canonical configuration text. Old ids keep working.
- Reuse `exact::Config::id` and `Config::from_id` (exact.rs, around lines 1510–1525) for named ids. Extract the single-worker settings parser and formatter from `exact/portfolio/text.rs` (around lines 69–145: `write_worker`, `nearest_named` and the setting keys) so that one exact worker's text is parsed and printed by the same code the portfolio uses. Do not parse a portfolio string and silently discard its other workers or thread settings: a text with more than one worker is a portfolio, or an error where one configuration is expected.
- Replace the mirrored ordinary DFS cases in `runner.rs` and `run_pbqp` with one named-config lookup. Keep separate adapters where they really differ: portfolio, parallel and proof runs, and the heuristics (`pbqp-compiler-rn-llvm.toml` names a heuristic id, which the override covers and the text form does not).
- When changing the bench dispatch arms, group them by family in the existing `crates/campion-bench/src/families/` modules. Keep `Adapter` concrete and statically dispatched: no type erasure, generated bindings or run-time plug-ins. Preserve the early validation in `checked_adapters` and the distinction between checksums of fetched and of decompressed data.
- When consolidating manifests, keep source comments and the historical reproduction instructions they carry.

ADR 0009 says a manifest names its one solver. Allowing an override amends that decision, and the user agreed to the amendment on 2026-12-29: a `--solver` on the command line may override the manifest's solver, and the redundant manifest copies may be deleted. Open tasks that ask for runs "on the new manifests" use the override instead, and the brief's Evaluation section must say so. Found by the review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`) and sized by the external review of 2026-12-12.

## Boundaries

- No named id changes its behaviour, seeds, limits or options.
- Preview ids in `algorithms.toml` keep their names.
- No new dispatch mechanism beyond the shared named-config lookup.

## Done when

- [x] `exact::Config` round-trips through a documented text form that shares its single-worker parser and formatter with the portfolio text form, and the runner and `campion-bench` accept that form wherever they accept a named id; a multi-worker text where one configuration is expected is an error.
- [x] `campion-bench --solver <id-or-text>` runs a manifest with that solver after the same compatibility checks as the manifest's own solver, and records the effective solver and canonical configuration in each result line.
- [x] The mirrored ordinary DFS cases in `runner.rs` and `campion-bench` are replaced by one named-config lookup, and portfolio, parallel, proof and heuristic adapters stay separate.
- [x] After the user agrees to the ADR 0009 amendment, the manifest copies that differ only in `solver` are consolidated to one per distinct body, keeping their comments, and `pbqp_study.py`, the `justfile` and the documentation pages name the surviving manifests.
- [x] A comparison of parsed bodies shows no setting lost, and each named id gives the same effective configuration and the same node counts as before for deterministic runs that finish on `benchmarks/pbqp-gap.toml`; searches that time out are compared only under a node budget.
- [x] ADR 0009 describes the override, and "Evaluation" in `brief.md` says a configuration runs on a track through `--solver`, not through a manifest copy.

## Validation

- Run `just check`.
- Run the gap manifest before and after and compare node counts and effective configurations.

## Result

Every exact PBQP configuration has a text form that prints and parses, runners and tools share one id lookup, and campion-bench --solver runs a manifest under another solver of the same family. The 104 PBQP manifests are now 24, one per instance set.

Validation:

- just rust, just python and just cpp exit 0 (4,605 Rust tests, 929 Python tests)
- 1.5 million random configurations round-trip through their text; 336 gap-track runs under 300,000 nodes are identical to the base
- just crosscheck-toulbar2 with --solver gives 0 failures on Python 3.11 and 3.14
- Independent review: PASS after two small corrections
