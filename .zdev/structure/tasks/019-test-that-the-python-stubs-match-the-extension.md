+++
schema_version = 1
id = "structure-019"
key = "stub-parity"
area = "structure"
status = "open"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# Test that the Python stubs match the extension

## Outcome

A pytest fails when `campion/_campion/*.pyi` and the compiled `campion._campion` module disagree on a name.

## Context

AGENTS.md asks to keep the `.pyi` stubs in step with the extension, but nothing tests it: `ty` checks the wrappers against the stubs, not the stubs against the compiled module. The stubs are in `bindings/python/campion/_campion/`, the extension in `bindings/python/src/`. Found by the in-progress review of 2026-11-14 (`.zdev/_notes/review-2026-11-14.md`).

## Boundaries

- Compare names only, not signatures.

## Done when

- [ ] A test compares the public names of each stub module with those of the compiled submodule in both directions and passes today.
- [ ] Removing a function from a stub, or adding one only to the extension, makes it fail.

## Validation

- Run `just python`.
