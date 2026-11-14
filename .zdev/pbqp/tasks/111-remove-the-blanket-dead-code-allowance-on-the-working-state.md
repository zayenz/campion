+++
schema_version = 1
id = "pbqp-111"
key = "working-dead-code"
area = "pbqp"
status = "open"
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

- [ ] The attribute is gone, and each item the compiler then reports is deleted, or kept behind `#[cfg(test)]` or a narrow allowance with a current reason.
- [ ] `just rust` passes.

## Validation

- Run `just rust`.
