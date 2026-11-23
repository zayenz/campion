+++
schema_version = 1
id = "scheduling-008"
key = "parallel-sgs"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-007"]
+++
# Add the parallel scheme and multipass

## Outcome

The parallel schedule-generation scheme under the same priority rules, and a multipass solver that keeps the best schedule over every scheme and rule, reach the library, `campion project rcpsp`, manifests and pages as `project.parallel_sgs` and `project.multipass`.

## Context

Use the same source as `serial-sgs` and reuse its timetable workspace in `cumulative`. The parallel scheme builds non-delay schedules. Multipass is deterministic, breaking ties by a stated order of scheme and rule.

## Done when

- [x] Every parallel and multipass schedule passes the checker on generated projects, and on small ones none is shorter than the oracle's makespan.
- [x] Multipass is never worse than any single scheme and rule on the same project.
- [x] With unlimited capacities, the parallel scheme reaches the CPM duration.
- [x] A counting-allocator test shows that a repeated parallel schedule does not allocate.
- [x] Both solvers work through `campion project rcpsp`. `benchmarks/project-parallel-sgs.toml` and `benchmarks/project-multipass.toml` run through `campion-bench`, and each solver has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/project-parallel-sgs.toml`, `benchmarks/project-multipass.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to `promote-project`.

## Result

Add the parallel schedule generation scheme and multipass over both schemes and all priority rules, sharing precedence grouping and the cumulative profile with serial-sgs, with CLI, bench, docs and experimental registry entries

Validation:

- just rust passed: fmt, clippy -D warnings, workspace tests, clustering-experimental feature, rustdoc -D warnings
- just bench on benchmarks/project-parallel-sgs.toml and benchmarks/project-multipass.toml passed with all records feasible and no contradiction against known values
