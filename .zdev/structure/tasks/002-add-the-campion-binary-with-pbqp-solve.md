+++
schema_version = 1
id = "structure-002"
key = "cli"
area = "structure"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["structure-001"]
+++
# Add the campion binary with pbqp solve

## Outcome

`campion pbqp solve instance.pbqp` solves an instance through `campion-runner` and prints the result, with an option to emit the JSON run record.

## Context

Read "Runner and command line" in `docs/architecture.md`. The crate is `campion-cli` and the binary is `campion`. D13 in `.zdev/pbqp/brief.md` lists later subcommands; add only `solve` now.

## Boundaries

- Add only the `solve` subcommand.

## Done when

- [ ] An integration test runs the binary on a fixture and checks the reported cost and status.
- [ ] An infeasible instance reports `Infeasible` with a distinct exit code.
- [ ] A missing or malformed file prints an error and exits non-zero.

## Validation

- Run `just check`.
- Run `just msrv`.
