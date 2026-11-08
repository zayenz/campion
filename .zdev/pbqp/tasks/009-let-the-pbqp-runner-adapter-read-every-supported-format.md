+++
schema_version = 1
id = "pbqp-009"
key = "runner-formats"
area = "pbqp"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
slice = "corpus"
blocked_by = []
+++
# Let the PBQP runner adapter read every supported format

## Outcome

`campion_pbqp::runner::BruteForce` reads every format the crate reads, so `campion-runner`, `campion-bench` and the CLI can run any supported PBQP file.

## Context

`crates/campion-pbqp/src/runner.rs` accepts only the `pbqp` format, although the crate reads `.pbqpgraph`, pbqp-papa JSON, `.wcsp`, `.cfn` and `.uai` (`src/formats.rs`). D8 in `.zdev/pbqp/brief.md` asks the adapter to read them all. `campion-runner` names the format by the file extension after any compression suffix (`crates/campion-runner/src/input.rs`), so pbqp-papa files arrive as `json`. The fixtures in `crates/campion-pbqp/tests/fixtures/` cover every format, and `tests/runner.rs` holds the runner tests. Its test `other_formats_are_named_in_the_error` uses `wcsp`, which becomes supported, so change it to a format that stays unsupported. The doc comments on the adapter in `runner.rs` and on `SolveArgs` in `crates/campion-cli/src/main.rs` say `.pbqp` only; update them.

## Boundaries

- Keep each reader's default digits; do not add new runner configuration.

## Done when

- [x] The adapter reads `pbqp`, `pbqpgraph`, `json` (pbqp-papa), `wcsp`, `cfn` and `uai` input with the matching reader.
- [x] A runner test solves the fixture of each format and the checker accepts each result.
- [x] An unsupported format is still refused with an error that names it, tested with a format that stays unsupported.
- [x] The adapter and CLI documentation name the supported formats.

## Validation

- Run `just check`.

## Result

The BruteForce runner adapter reads pbqp, pbqpgraph, json (pbqp-papa), wcsp, cfn and uai, each with its reader's default digits. A runner test solves each format's fixture and checks it with the checker. The unsupported-format test now uses hdf5, and the adapter and CLI docs list the supported formats.

Validation:

- just check
- zdev check pbqp --format json
- git diff --check
- independent verification (codex gpt-6.1-sol)
