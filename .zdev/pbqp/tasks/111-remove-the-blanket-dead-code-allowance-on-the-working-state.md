+++
schema_version = 1
id = "pbqp-111"
key = "working-dead-code"
area = "pbqp"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Remove the blanket dead-code allowance on the working state

## Outcome

The `working` module compiles without `#[allow(dead_code)]`.

## Context

`crates/campion-pbqp/src/lib.rs` allows dead code on the whole `working` module with the reason "search and proof logging build on the trail, the observer and its events". Both are built now, so the allowance only hides unused kernel API in the crate's largest module. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Done when

- [x] The attribute is gone, and each item the compiler then reports is deleted, or kept behind `#[cfg(test)]` or a narrow allowance with a current reason.
- [x] `just rust` passes.

## Validation

- Run `just rust`.

## Result

Removed the blanket dead-code allowance on mod working. Test-only kernel API (oriented and reparametrised infinities, the observer accessor, created-edge origin, Scope, antecedents and the into_owned family) is gated with cfg(test); produced-edge iteration and the created-edge matrix are gated with cfg(any(test, feature = proof)). Origin::derived_at stays under one narrow field allowance citing the brief's conflict-analysis readiness decision. No live code path changed.

Validation:

- Clippy with -D warnings clean for default, no-default-features, proof only, all-features all-targets and the workspace; just rust 2727 passed; campion-pbqp release tests 528 passed. Independent verifier PASS.
