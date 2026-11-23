+++
schema_version = 1
id = "structure-019"
key = "stub-parity"
area = "structure"
status = "done"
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

- [x] A test compares the public names of each stub module with those of the compiled submodule in both directions and passes today.
- [x] Removing a function from a stub, or adding one only to the extension, makes it fail.

## Validation

- Run `just python`.

## Result

Added a pytest check that the public names in each campion._campion .pyi stub match the compiled extension module in both directions.

Validation:

- just python passed (maturin develop, ruff format and lint, ty, pytest 679 passed)
- Independent verification confirmed the test fails when a stub hides a name or the extension has an extra name
