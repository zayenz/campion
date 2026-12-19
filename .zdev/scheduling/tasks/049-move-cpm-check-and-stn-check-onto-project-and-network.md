+++
schema_version = 1
id = "scheduling-049"
key = "project-scheduling-check-methods"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Move cpm::check and stn::check onto Project

## Outcome

CPM and STN result checking is invoked as two methods on `Project`, the model type that both free functions `cpm::check` and `stn::check` take, rather than as those free functions.

## Context

`docs/conventions.md` ("Known deviations") lists `cpm::check` and `stn::check` in `campion-project-scheduling` as free functions rather than methods on the model, against the convention `model.check_<certificate>()` (for example `Instance::check_cut`). Both take `&Project`: `crates/campion-project-scheduling/src/cpm/check.rs:36` checks a `cpm::Analysis`, and `crates/campion-project-scheduling/src/stn/check.rs:36` checks a `stn::Consistency`. There is no separate network type, so both methods go on `Project`, with names that tell the two certificates apart, such as `Project::check_cpm` and `Project::check_stn`. Callers today are the crate's tests and `crates/campion-bench/src/families/project.rs:154,187`.

## Boundaries

- Update Rust callers, bindings, CLI, tests, algorithm docs, and `docs/conventions.md`.
- Do not alter CPM or STN verification logic or error types.

## Done when

- [x] `Project` exposes two check methods that replace the free functions `cpm::check` and `stn::check`.
- [x] All tests, docs, CLI, and bindings compile and pass.
- [x] `docs/conventions.md` no longer lists the `cpm::check` and `stn::check` deviation.

## Validation

- Run `cargo test -p campion-project-scheduling --locked`.
- Run `just check`.

## Result

Project::check_cpm(&self, &Analysis) and Project::check_stn(&self, &Consistency) replace the free functions cpm::check and stn::check (logic and Violation types unchanged; the modules re-export only Violation); tests, doctests, campion-bench, benchmark comments and algorithm docs use the methods; docs/conventions.md drops the deviation, leaving contraction_hierarchy::check_query as the only free check function.

Validation:

- just rust passed (implementer and verifier, on the branch rebased onto main); independent verifier pass after one doc-comment correction
