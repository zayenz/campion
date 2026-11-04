# 0003. One Python extension

## Status

Accepted, 2026-11-04.

## Context

Separately compiled PyO3 extension modules cannot share Rust types. A graph
built in one module could not be passed to a solver in another without
copying it through plain data ([Python](../architecture.md#python)).

## Decision

One unpublished crate, `campion-python`, builds the extension
`campion._campion`. Each family has a binding module inside it, exposed as
`campion.pbqp`, `campion.graph` and so on, with typed Python wrappers and
stubs. Campion ships one wheel, named `campion`.

## Consequences

Types cross family boundaries freely in Python. The single wheel grows as
families are bound; users cannot install a single family alone. PyO3 code stays
out of the library crates.

## Alternatives considered

- A wheel per family, which cannot share types.
- `#[pyclass]` code inside each family crate behind a `python` feature,
  which would bring PyO3 into the library crates.
