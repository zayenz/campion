+++
schema_version = 1
id = "structure-024"
key = "geometry-predicates"
area = "structure"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = []
+++
# Add campion-geometry with exact 2-D predicates

## Outcome

The foundation crate `campion-geometry` provides 2-D points, axis-aligned boxes and line segments over `i64` or `f64`, with exact orientation and segment-crossing predicates.

## Context

The user decided on 2026-11-30 to add a shared geometry crate, mined from the simplified STR index of the half-checking propagators code (`.zdev/_notes/half-checking-propagators.md`); "Shared geometry" in the [brief](../brief.md) records the decisions. It is a foundation crate beside `campion-random`: follow ADR 0001 and "Crates and layers" in `docs/architecture.md`, and add its row there. A sealed `Coordinate` trait is implemented for `i64` and `f64`, as `campion-clustering`'s sealed coordinate trait is (`crates/campion-clustering/src/points.rs`). Types: `Point`, `BoundingBox` and `LineSegment`; f64 constructors reject NaN and infinite values. Predicates: orientation of three points; whether two segments intersect, with collinear, touching and zero-length cases defined; box intersection and containment; squared distance from a box to a point. All are exact for both types: `i64` through `i128` intermediates with overflow ruled out by a stated coordinate bound or checked arithmetic; `f64` through adaptive exact arithmetic in the style of Shewchuk. A small maintained crate that builds on Rust 1.88 (such as `robust`) is acceptable; otherwise write it. `geometry.h` in the half-checking code shows intent only.

## Boundaries

- No spatial index in this task; `structure-025` adds it.
- 2-D only.
- No runner adapter, registry entry or command: these are building blocks.

## Done when

- [x] Orientation and segment intersection agree with an exact-rational oracle on generated `i64` and `f64` inputs, including collinear, touching, zero-length and near-degenerate `f64` cases.
- [x] f64 constructors reject NaN and infinite values, and the `i64` coordinate bound or overflow error is tested at the bound.
- [x] The crate is in the workspace, `docs/architecture.md` lists it, and a documentation page states the exactness guarantees.

## Validation

- Run `just rust`.
- Run `just msrv`.

## Result

Added the campion-geometry foundation crate with exact orientation, squared-distance and segment-intersection predicates for bounded i64 and f64 coordinates, and documented its exactness guarantees.

Validation:

- just rust steps passed: rustfmt check, workspace clippy -D warnings, cargo test --workspace, clustering-experimental clippy and tests, cargo doc -D warnings
- just msrv under Rust 1.88.0 compiled the workspace and passed geometry unit, property and doc tests (run later hit the time limit on unrelated crates)
- git diff --check clean
