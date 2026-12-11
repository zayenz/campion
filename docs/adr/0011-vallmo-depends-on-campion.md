# 0011. vallmo depends on Campion

## Status

Accepted, 2026-11-04. Amended 2026-12-09.

## Context

vallmo, the planned Rust constraint programming system, may reuse Campion
algorithms inside propagators ([Relation to vallmo](../architecture.md#relation-to-vallmo)).

## Decision

vallmo may depend on Campion; Campion never depends on vallmo. Campion has no
general constraint programming engine: no propagation framework, search engine
or modelling layer for other code to build on. A Campion solver may still
propagate and search internally when that is how its problem class is solved,
as the PBQP solver's soft arc consistency and branch and bound, the
maximum-clique branch and bound and Carlier's algorithm do. That machinery
serves the family's own instance type and stays private to the family.

The code that turns Campion algorithms into propagators lives in vallmo, as does
every rule whose only purpose is to narrow the domains of a vallmo model.
Algorithms that propagators will reuse expose embeddable APIs: reusable
workspaces with no allocation per call, incremental updates where the algorithm
supports them, deterministic results and no global state.

### Amendment, 2026-12-09

The decision first said that Campion has no constraint programming engine,
propagation framework or search tree. Read literally, that rules out exact
solvers Campion already holds: the PBQP solver propagates over a trail and
searches depth-first and best-first, and the maximum-clique and Carlier
solvers branch and bound. The intent was to keep a general engine out of
Campion, not to forbid search inside a solver for one problem class. The line
is now drawn by what the machinery serves. A solver for a Campion instance type
stays in Campion; a framework for general models belongs to vallmo. A solver
for general cost function networks would therefore be vallmo's, and whether the
PBQP solver then moves there is decided at that point.

## Consequences

Campion's APIs must be fit for inner loops, not only for whole-instance
solving. A family solver may grow its own trail, propagation and search, but
does not expose them as a framework.

## Alternatives considered

- Independent projects with no dependency, and a shared lower crate for both.
- Moving every solver with internal search to vallmo. Such solvers handle one
  fixed problem class, carry Campion's formats, proofs and bindings, and fit no
  vallmo solver.
