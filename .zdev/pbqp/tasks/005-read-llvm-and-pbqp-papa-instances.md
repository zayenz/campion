+++
schema_version = 1
id = "pbqp-005"
key = "compiler-converters"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["pbqp-004", "pbqp-003"]
+++
# Read LLVM and pbqp-papa instances

## Outcome

`campion-pbqp` reads LLVM `.pbqpgraph` dumps and pbqp-papa JSON into the model.

## Context

Read [the format notes](../background/instances-and-formats.md) and [the reference implementations](../background/reference-implementations.md). Use Iris where it can express the format. pbqp-papa is JSON, so if Iris cannot express it, write the reader by hand and say why in the module documentation. The S0 exit criterion asks that samples load. The three public pbqp-papa files are SPEC-derived and the brief forbids redistributing them, so write tiny synthetic fixtures in both formats, each with a hand-computed optimum.

## Boundaries

- Do not build LLVM to produce dumps.
- Do not commit the pbqp-papa sample files.

## Done when

- [x] Both readers load their fixtures into the model.
- [x] The brute-force solver reproduces each fixture's hand-computed optimum and the checker accepts the result.
- [x] The pbqp-papa `"∞"` cost string and LLVM infinities map to infinite costs.

## Validation

- Run `just check`.
- Run `just msrv`.

## Result

Added readers for LLVM .pbqpgraph dumps through an Iris spec and pbqp-papa JSON by hand, with synthetic fixtures whose hand-computed optima the brute-force solver reproduces and the checker accepts. Moved shared cost conversion and read errors up to the formats module.

Validation:

- just check; just msrv; cargo check -p campion-pbqp --no-default-features; zdev check pbqp; git diff --check; independent verifier pass on snapshot Wd01aab9d131a49a2
