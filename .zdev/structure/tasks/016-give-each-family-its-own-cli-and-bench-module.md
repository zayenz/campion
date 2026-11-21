+++
schema_version = 1
id = "structure-016"
key = "split-cli-bench"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Give each family its own CLI and bench module

## Outcome

Adding a family's command or generator source adds a file and one registration line, instead of editing `crates/campion-cli/src/main.rs` and `crates/campion-bench/src/manifest.rs`.

## Context

`crates/campion-cli/src/main.rs` is the CLI's only source file (about 1,370 lines, importing all eight families) and was touched by 31 commits since 2026-11-11. `crates/campion-bench/src/manifest.rs` is about 3,250 lines holding the manifest schema, about 25 generator sources for every family and about 2,170 lines of per-solver tests. Parallel agents conflict in both, and about 50 open binding and promotion tasks will touch them again. Move each family's subcommand into its own CLI module and each family's generator sources and manifest tests into its own bench module. Run it alone, not in a parallel batch, because it moves the files other tasks edit. Keep the explicit match arms: the compiler checks them. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- A pure move: no behaviour, output, flag or manifest changes.
- Introduce no registry trait or macro.

## Done when

- [x] The CLI has one module per family subcommand, and `main.rs` holds only shared code and the dispatch.
- [x] The bench crate has one module per family for generator sources and their manifest tests, and `manifest.rs` holds the schema.
- [x] The CLI and bench tests pass without changes to their expectations.

## Validation

- Run `just rust`.

## Result

Each family's CLI subcommand now lives in its own module under campion-cli/src, and its bench generator sources and manifest tests in campion-bench/src/families; main.rs and manifest.rs keep only shared code, the dispatch and the schema. A pure move: tests and help output are unchanged.

Validation:

- just rust passed (implementer and verifier); help output for all subcommands identical to baseline; independent verifier pass
