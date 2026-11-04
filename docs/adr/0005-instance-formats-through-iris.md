# 0005. Instance formats through Iris

## Status

Accepted, 2026-11-04.

## Context

Solvers must read many existing text instance formats. Iris, the declarative
reader-spec language from Gecode, reads such formats into named, typed arrays,
with Rust, Python and C++ implementations
([Instance formats](../architecture.md#instance-formats)).

## Decision

Campion reads text instance formats with Iris. The crate that needs a format
owns its reader specs, checks them at compile time with `gecode_iris::iris!`,
and maps the data to its model. Specs that already exist in Iris's format
library are reused, and general formats that Campion needs are contributed to
that library. Writers, and any binary formats, are hand-written in the family
crate.

## Consequences

Format support is declarative and shared with Gecode, and C++ and Python users
can read the same formats with the Iris libraries. Campion's crates.io
releases wait for the published Iris crates. Writers are still Campion's own
work.

## Alternatives considered

- A central `campion-formats` crate, which would depend on every family.
- Hand-written parsers per format.
