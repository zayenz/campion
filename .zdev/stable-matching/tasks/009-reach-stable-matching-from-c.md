+++
schema_version = 1
id = "stable-matching-009"
key = "cpp"
area = "stable-matching"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["stable-matching-007"]
+++
# Reach stable matching from C++

## Outcome

Every preview algorithm in `campion-stable-matching` is available from `campion/stable_matching` with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp/src/path_search.rs` and its tests in `bindings/cpp/tests/`. An instance is an opaque handle built from preference lists. Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] A builder error is reported to C++, a roommates instance without a stable matching gives the infeasible outcome, and the generated headers are committed.

## Validation

- Run `just check`.
