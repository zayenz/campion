+++
schema_version = 1
id = "scheduling-001"
key = "project-model"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-project-scheduling with its model, checker and generator

## Outcome

A new `crates/campion-project-scheduling` crate lets a caller build a project of activities with durations, generalised precedences with minimum and maximum time lags, and renewable resources; check a schedule of start times independently; and generate seeded projects behind `generators`.

## Context

Read the [brief](../brief.md): the crate table, "Terms and settled decisions", "Model semantics (2026-11-11)" and "Testing". Read "Family crates" and "Maturity" in `docs/architecture.md`. Every project solver reads this model: CPM, temporal networks and the schedule-generation schemes. Lags are start-to-start: a generalised precedence (i, j, l) means S_j ≥ S_i + l, for an l of either sign, so a plain finish-start precedence is l = p_i. A maximum lag d from i to j is stored as the precedence (j, i, −d). Start times are at least 0, the time origin. The model also holds an optional project deadline. RCPSP/max is in the model's scope, although no solver in this area schedules it with resources yet. Time is `i64`, and sums are checked on entry rather than saturating (brief, "Time and costs"). Copy the crate layout, lints and features from `crates/campion-path-search`, and the builder-error style from `crates/campion-pbqp`. Add the crate to the workspace members in `Cargo.toml`, on the workspace version. The checker implements `campion_core::SolutionChecker` (`crates/campion-core/src/check.rs`) and recomputes everything from the model: every start is at least 0, every lag holds, and no resource is used above its capacity at any time. A wrong claimed makespan is a `CheckError::WrongCost`. The timetable profile in the `cumulative` module belongs to `serial-sgs`, so the checker sweeps resource events on its own.

## Boundaries

- Do not add solvers, formats, a runner adapter or a command.

## Done when

- [x] A test builds a project with minimum and maximum lags, lags of both signs, several resources, zero-duration activities and a deadline through the public builder, and a maximum lag reads back as the precedence (j, i, −d).
- [x] The builder rejects invalid activity references, negative durations, demands above capacity and values whose sums could overflow, each with a typed error.
- [x] The checker accepts a hand-checked feasible schedule. It rejects a negative start, a broken minimum lag, a broken maximum lag and an overloaded resource, each with a typed violation naming the activity, lag or resource and the time, and a wrong claimed makespan with `CheckError::WrongCost`.
- [x] Seeded generators behind `generators` produce precedence-only projects, projects with maximum lags and resource-constrained projects, and the same seed gives the same project.
- [x] The crate is a workspace member with `publish = false`.

## Validation

- Run `just rust`.
- Run `cargo test -p campion-project-scheduling --features generators`.

## Result

Added campion-project-scheduling with the project model, a validating builder with typed errors, an independent schedule checker with typed violations, and seeded generators behind the generators feature.

Validation:

- just rust passed (fmt check, clippy -D warnings, workspace tests, doc -D warnings)
- cargo test -p campion-project-scheduling --features generators passed
