# 0011. vallmo depends on Campion

## Status

Accepted, 2026-11-04.

## Context

vallmo, the planned Rust constraint programming system, may reuse Campion
algorithms inside propagators ([Relation to vallmo](../architecture.md#relation-to-vallmo)).

## Decision

vallmo may depend on Campion; Campion never depends on vallmo. Campion has no
constraint programming engine, propagation framework or search tree. The code
that turns Campion algorithms into propagators lives in vallmo. Algorithms that
propagators will reuse expose embeddable APIs: reusable workspaces with no
allocation per call, incremental updates where the algorithm supports them,
deterministic results and no global state.

## Consequences

Campion's APIs must be fit for inner loops, not only for whole-instance
solving.

## Alternatives considered

Independent projects with no dependency, and a shared lower crate for both.
