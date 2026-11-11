+++
schema_version = 1
id = "stable-matching-008"
key = "python"
area = "stable-matching"
status = "open"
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

- [ ] Each solver has a pytest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] Asymmetric acceptability raises a Python exception, and a roommates instance without a stable matching gives the infeasible outcome.

## Validation

- Run `just check`.
