# 0001. Library first, a thin core and one crate per problem class

## Status

Accepted, 2026-11-04.

## Context

Campion hosts many algorithms and solvers, developed side by side, and vallmo
may embed some of them. The workspace split decides what each crate costs to
build and depend on, and whether different parts can mature at different
rates ([Crates and layers](../architecture.md#crates-and-layers)).

## Decision

Campion is library first: Rust APIs come first, and the command line, file
formats, benchmarks and bindings are thin layers over them.

The workspace has a thin `campion-core`, foundation crates for shared
building blocks (`campion-graph`, `campion-proof`), one family crate per
problem class (`campion-pbqp`), and a `campion` facade that re-exports each
family behind a feature. Core holds only cross-family vocabulary: the `Cost`
trait, solve status and outcome, limits, budgets, cancellation, statistics and
solution checking.

A family crate holds one problem class: its model, its formats and all of its
solvers as modules. Related problem classes, such as weighted CSP or pairwise
MRF inference next to PBQP, get their own crates with converters, rather than
an early general model.

## Consequences

Core changes rarely, and a family pays only for what it uses. A family crate
can mature at its own pace. Some code may be repeated between related families
until a second user justifies extracting it. Crates are created only when a
consumer needs them.

## Alternatives considered

- A single `campion` crate with modules per family. Simpler at first, but
  slow to build and unable to give parts different maturity levels.
- A crate per algorithm. Maximum isolation, but too many crates to publish.
- A thick core with graphs, all formats and generic solver traits. Every
  family would pay for it, and core would change constantly.
- Families organised by technique (branch and bound, local search).
- A general graphical-model crate with PBQP as one view of it. It would design
  the generality before there is a second user.
