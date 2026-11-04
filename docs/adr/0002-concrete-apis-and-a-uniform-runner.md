# 0002. Concrete solver APIs, a uniform runner and one command-line tool

## Status

Accepted, 2026-11-04.

## Context

Benchmarks, the command line and cross-checks need to drive every solver the
same way, but generic solver traits tend to force awkward generics into
library APIs ([Runner and command line](../architecture.md#runner-and-command-line)).

## Decision

Families expose concrete, idiomatic APIs that use the core vocabulary. There
is no generic `Solver` or `Problem` trait in core.

`campion-runner` defines a small adapter trait (instance in; outcome,
statistics and certificate out) and a versioned JSON run record. Each family
implements the adapter behind an optional `runner` feature. `campion-cli`
builds a single `campion` binary with a subcommand per family, and
`campion-bench` reuses the runner.

## Consequences

Library users see natural APIs. Harnesses written once work for every family.
Core carries no serialisation or output schema. Each family writes one adapter.

## Alternatives considered

- A generic trait in core that every solver implements.
- No uniformity, with harnesses written per family.
- A binary per family, which would repeat argument handling and output
  formats.
- The runner in core, which would bring serde and the run record into core.
