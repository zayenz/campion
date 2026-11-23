+++
schema_version = 1
id = "scheduling-007"
key = "project-oracle"
area = "scheduling"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["scheduling-006"]
+++
# Add the brute-force oracle for project scheduling

## Outcome

`campion_project_scheduling::brute_force` finds an optimal makespan for small RCPSP instances by enumerating precedence-feasible activity lists through the serial scheme. It has an adapter and an experimental registry entry, `project.brute_force`.

## Context

Read "Brute-force oracles" in the brief. It marks the optimality of this enumeration *Unverified*, so validate it against an independent time-indexed brute force in the tests. That test enumerates integer start times up to a horizon, such as the sum of durations and extra lags, and shares no code with the serial scheme. The oracle accepts what the schemes accept, classical RCPSP. Follow `campion_path_search::brute_force` and its experimental entry in `algorithms.toml`. Place it outside `experimental::`, as ADR 0006 and "Maturity" in `docs/architecture.md` allow, and add the module to the checked paths in `crates/campion/tests/registry.rs`. As in `pbqp-003`, the oracle honours `Limits` and refuses instances above a stated size rather than running without end.

## Done when

- [x] On tiny generated projects, the oracle's makespan equals that of the time-indexed brute force, and it returns the optimum on hand-solved fixtures, including one where the LFT rule is not optimal.
- [x] On small generated projects, no serial-scheme schedule is shorter than the oracle's makespan, and with unlimited capacities the oracle equals the CPM duration.
- [x] The oracle refuses instances above its limit, and stopping on a limit never reports `Optimal`.
- [x] `algorithms.toml` has an experimental `project.brute_force` entry, and the registry test passes.

## Validation

- Run `just rust`.

## Result

Add an exhaustive activity-list oracle for classical project scheduling (project.brute_force, experimental): depth-first enumeration of precedence-feasible activity lists decoded by the serial scheme, with a 2^22 list size refusal, Limits support, CPM deadline check and a runner adapter.

Validation:

- just rust exited 0 (fmt, clippy -D warnings, workspace tests, clustering-experimental tests, rustdoc -D warnings)
- Reran project-scheduling brute_force, runner and serial_sgs tests and the campion registry test: 9, 12, 11 and 8 tests passed
- Independent verification passed against snapshot W02abe646c0181352
