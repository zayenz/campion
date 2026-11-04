# 0007. Lockstep versioning

## Status

Accepted, 2026-11-04.

## Context

Campion ships several crates, a Python wheel and a C++ package that must agree
with each other ([Versioning and releases](../architecture.md#versioning-and-releases)).

## Decision

All published crates, the wheel and the C++ archive share one version. Before
1.0, a breaking change bumps the minor version. One changelog has a section per
family.

## Consequences

Releases and compatibility are simple to explain. An unchanged crate still
gets a new version at each release.

## Alternatives considered

Independent versions per crate, and lockstep for the core, facade and bindings
only.
