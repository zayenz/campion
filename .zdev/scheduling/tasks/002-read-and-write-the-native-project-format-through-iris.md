+++
schema_version = 1
id = "scheduling-002"
key = "project-format"
area = "scheduling"
status = "open"
complexity = "standard"
afk = true
priority = "high"
blocked_by = ["scheduling-001"]
+++
# Read and write the native project format through Iris

## Outcome

`campion-project-scheduling` reads a native project format through an Iris spec and writes it by hand, behind the default `formats` feature, with a written specification.

## Context

Read "Formats" in the brief, "Instance formats" in `docs/architecture.md` and ADR 0005. Follow `crates/campion-pbqp/formats/pbqp.md` and `pbqp.iris` with their reader in `crates/campion-pbqp/src/formats`, and see `crates/campion-graph/src/formats/sp.rs` for the `gecode_iris::iris!` macro. The format carries everything the model holds: durations, minimum and maximum lags, and resources with their demands. Generated benchmark entries are written in this format, so a manifest's checksum pins the writer's output (architecture, "Benchmarking"). PSPLIB belongs to `psplib-j30`.

## Done when

- [ ] A specification with a grammar sits beside the `.iris` spec in `crates/campion-project-scheduling/formats/`.
- [ ] Generated projects of every kind round-trip through write and read to an equal model.
- [ ] A malformed file gives a typed error that names the line, and a file the builder refuses gives the builder's error.

## Validation

- Run `just rust`.
