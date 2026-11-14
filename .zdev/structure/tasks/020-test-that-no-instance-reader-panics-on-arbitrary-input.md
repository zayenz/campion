+++
schema_version = 1
id = "structure-020"
key = "readers-never-panic"
area = "structure"
status = "open"
complexity = "standard"
afk = true
priority = "low"
blocked_by = []
+++
# Test that no instance reader panics on arbitrary input

## Outcome

Every text instance reader returns a value or a typed error for any input string, shown by a property test per reader.

## Context

The readers are reachable from the command line, Python and C++ with untrusted files: about ten in `crates/campion-graph/src/formats`, and those of pbqp, flow, project-scheduling, stable-matching and clustering. No test feeds them arbitrary input. Use `property_config` from `campion-testkit` and generate both arbitrary strings and mutations of a valid fixture, since arbitrary strings rarely pass the header. A panic inside Iris itself is reported upstream and recorded in the task result, not worked around here. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [ ] Each reader has a property test over arbitrary strings and over mutated valid fixtures that asserts the reader returns without panicking.
- [ ] Every panic the tests find in Campion code is fixed with a typed error.

## Validation

- Run `just rust`.
