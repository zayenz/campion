+++
schema_version = 1
id = "structure-015"
key = "workspace-lints"
area = "structure"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Forbid unsafe code through workspace lints

## Outcome

A `[workspace.lints]` table forbids `unsafe_code`, every crate inherits it, and the crates that need unsafe code override it explicitly.

## Context

No crate sets lints today, and the only hand-written `unsafe` under `crates/` is the counting allocator in `crates/campion-testkit/src/lib.rs`. The binding crates `bindings/python` and `bindings/cpp` generate or need unsafe code through PyO3 and Diplomat. `just rust` already runs clippy and rustdoc with warnings denied. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Add no other lint in this task.

## Done when

- [ ] `Cargo.toml` has `[workspace.lints.rust]` with `unsafe_code = "forbid"`, and every member has `lints.workspace = true` or an explicit override with its reason.
- [ ] `just check` passes.

## Validation

- Run `just check`.
