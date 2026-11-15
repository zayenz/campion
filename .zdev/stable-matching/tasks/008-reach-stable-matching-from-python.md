+++
schema_version = 1
id = "stable-matching-008"
key = "python"
area = "stable-matching"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["stable-matching-007"]
+++
# Reach stable matching from Python

## Outcome

Every preview algorithm in `campion-stable-matching` is available from `campion.stable_matching`, on instances built from preference lists, with the same results as Rust.

## Context

Follow the `campion.path_search` binding: `bindings/python/src/path_search.rs`, `bindings/python/campion/path_search.py` and its stub in `bindings/python/campion/_campion/`. Instances are built from Python lists of preferences, with capacities and optional pair weights, and builder errors map to Python exceptions. Keep the stubs in step.

## Done when

- [x] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [x] Asymmetric acceptability raises a Python exception, and a roommates instance without a stable matching gives the infeasible outcome.

## Validation

- Run `just check`.

## Result

campion.stable_matching exposes gale_shapley, irving and optimal (egalitarian and weight objectives) over TwoSided and Roommates instances built from preference lists with optional capacities and weights, plus read through the Rust formats::read; errors map to ValueError, solves release the GIL, stubs and algorithm docs updated, and pytest covers each solver on the committed fixtures.

Validation:

- just check exited 0 (rustfmt, Clippy -D warnings, workspace tests, docs, maturin develop, ruff, ty, pytest 591 passed, C++ build, ctest, clang-format, clang-tidy, archive test)
- Independent verification passed against snapshot W40818c64816fac60 with no findings
