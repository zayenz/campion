+++
schema_version = 1
id = "stable-matching-001"
key = "model"
area = "stable-matching"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-stable-matching with the model, its file format and the stability checker

## Outcome

A new family crate, `campion-stable-matching`, builds two-sided instances with receiver capacities and one-sided roommates instances, reads and writes them in a Campion text format with an Iris spec, and checks a matching for blocking pairs without trusting a solver.

## Context

This is the crate's first task. Read "Terms and settled decisions" and "Boundaries and non-goals" in the [brief](../brief.md), and "Settled decisions" in the `graph` [brief](../../graph/brief.md). "Family crates" and "Instance formats" in `docs/architecture.md` give the crate's contents and features; model its `Cargo.toml` on `crates/campion-path-search`. There is no standard format, so this task defines one: a single Iris spec in `crates/campion-stable-matching/formats/` for both kinds of instance, a hand-written writer, and the format documented in the module. Follow `crates/campion-graph/formats/` and `src/formats/` for the reader's shape and its errors with line numbers. The format also carries an optional weight per acceptable pair, which the minimum-weight mode of `stable.optimal` needs, so that the format is defined in one place. Lists may be incomplete, so a stable matching may leave agents unmatched, and being unmatched ranks below every acceptable partner. A mutually acceptable pair blocks when each agent is unmatched or prefers the other to its partner; in hospitals/residents the hospital side of that test is being under capacity or preferring the resident to its worst assignee. The checker runs in O(total list length), as the brief requires, from rank tables built once.

## Done when

- [x] The builder rejects asymmetric acceptability, an agent listed twice in one list, an id out of range and an invalid capacity, each as its own error.
- [x] A fixture of each kind reads to the expected instance, writing then reading an instance gives the same instance, and malformed lines give read errors with their line numbers.
- [x] The checker accepts hand-built stable matchings for marriage, hospitals/residents and roommates, including incomplete lists with an unmatched agent.
- [x] The checker rejects a matching with a blocking pair, naming the pair, including a pair in which one or both agents are unmatched, and one with an unacceptable pair, an agent matched twice or a hospital over capacity.
- [x] `crates/campion-stable-matching/Cargo.toml` has `publish = false` and the family features from `docs/architecture.md`.

## Validation

- Run `just rust`.

## Result

Added campion-stable-matching with the stable marriage, hospitals/residents and roommates model, its validating builder, the .stable file reader and writer with line-numbered errors, and the stability checker that names blocking pairs.

Validation:

- just rust passed: fmt check, clippy -D warnings, workspace tests and rustdoc -D warnings
- Independent verification passed against snapshot Wb8692e66189d2c81 with no findings
