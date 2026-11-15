+++
schema_version = 1
id = "stable-matching-009"
key = "cpp"
area = "stable-matching"
status = "done"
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

- [x] Each solver has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] A builder error is reported to C++, a roommates instance without a stable matching gives the infeasible outcome, and the generated headers are committed.

## Validation

- Run `just check`.

## Result

Added a Diplomat bridge exposing gale_shapley, irving and optimal through campion::stable_matching with TwoSided and Roommates builders and Iris-backed readers, one ctest per solver on the committed fixtures, regenerated headers, and C++ sections in the three algorithm pages.

Validation:

- just check exited 0: cargo fmt, clippy, workspace tests, docs, Python build and tests (609 passed), ffi-check, CMake build, ctest 9 of 9 including campion_stable_matching, clang-format, clang-tidy and the archive consumer test.
