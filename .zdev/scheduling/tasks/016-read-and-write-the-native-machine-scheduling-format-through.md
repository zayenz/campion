+++
schema_version = 1
id = "scheduling-016"
key = "machine-format"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-015"]
+++
# Read and write the native machine-scheduling format through Iris

## Outcome

`campion-machine-scheduling` reads a native format through an Iris spec and writes it by hand, behind the default `formats` feature, with a written specification.

## Context

Read "Formats" in the brief, "Instance formats" in `docs/architecture.md` and ADR 0005, and follow `crates/campion-pbqp/formats/pbqp.md` as `project-format` does. The format carries every environment, objective and job attribute of the model, including the fmax costs. Generated benchmark entries are written in it. The OR-Library weighted-tardiness reader is later work, with Tanaka's SSDP (brief, "Later").

## Done when

- [x] A specification with a grammar sits beside the `.iris` spec in `crates/campion-machine-scheduling/formats/`.
- [x] Generated instances of every environment and objective round-trip through write and read to an equal model.
- [x] A malformed file gives a typed error that names the line, and a file the builder refuses gives the builder's error.

## Validation

- Run `just rust`.

## Result

campion-machine-scheduling reads its native format through an Iris spec and writes it by hand behind the default formats feature, with a grammar specification in formats/machine.md; all environments and objectives round-trip, malformed files give line-located typed errors and builder refusals give the builder's error.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests including tests/formats.rs, docs -D warnings)
- Independent verification against snapshot W284b22f51ae9eaa9 passed
