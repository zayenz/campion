+++
schema_version = 1
id = "scheduling-015"
key = "machine-model"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
blocked_by = []
+++
# Add campion-machine-scheduling with its model, checker and generator

## Outcome

A new `crates/campion-machine-scheduling` crate lets a caller build jobs, with processing times, release dates, due dates, weights, precedences and a preemption flag, on one, identical (P), uniform (Q) or unrelated (R) machines with an objective. A caller can check a schedule independently and generate seeded instances behind `generators`.

## Context

Read the [brief](../brief.md): the crate table, with the objectives Cmax, Lmax, ΣwC, ΣU, ΣwU, ΣwT and fmax, "Terms and settled decisions", "Model semantics (2026-11-11)" and "Testing". Read "Family crates" in `docs/architecture.md`. There is no α|β|γ dispatcher: each algorithm later checks its own preconditions on this model, so the model answers queries such as whether jobs have release dates or precedences. For fmax, each job's cost is the weighted lateness w_j·(C_j − d_j) with w_j ≥ 0, or, in its place, a non-decreasing step table of integer (time, cost) breakpoints; nothing else. Uniform machines have integer speeds s_i ≥ 1, and job j takes ceil(p_j / s_i) on machine i. No preemptive algorithm for uniform machines is in this area. A schedule is a set of pieces (machine, job, start, end), with one piece per job when preemption is off. Copy the crate layout from `crates/campion-path-search` and add the crate to the workspace members. The checker implements `campion_core::SolutionChecker` and recomputes the objective from the pieces with checked sums. A wrong claimed objective is a `CheckError::WrongCost`. Fixed intervals get their own small model in `interval-selection`.

## Boundaries

- Do not add solvers, formats, a runner adapter or a command.

## Done when

- [x] A test builds an instance for each machine environment and each objective through the public builder, including fmax with weighted lateness and with step tables.
- [x] The builder rejects invalid references, negative times, negative fmax weights, step tables that decrease or whose times do not increase, speeds below 1, a precedence cycle and values whose objective could overflow, each with a typed error.
- [x] On uniform machines, the checker takes job j's duration on machine i as ceil(p_j / s_i), shown by a hand-checked fixture.
- [x] The checker accepts hand-checked preemptive and non-preemptive schedules. It rejects overlapping pieces on a machine, a job on two machines at once, a start before the release date, a broken precedence, missing work and preemption where it is off, each with a typed violation, and a wrong claimed objective with `CheckError::WrongCost`.
- [x] Seeded generators behind `generators` produce instances for each environment, with optional release dates, due dates, weights and precedences, and the same seed gives the same instance.
- [x] The crate is a workspace member with `publish = false`.

## Validation

- Run `just rust`.
- Run `cargo test -p campion-machine-scheduling --features generators`.

## Result

Added the campion-machine-scheduling crate: a validated builder for single, identical, uniform and unrelated machine instances with seven objectives, a SolutionChecker that recomputes the objective with checked arithmetic and reports typed violations, and seeded generators behind the generators feature.

Validation:

- just rust passed (fmt check, workspace clippy -D warnings, workspace tests, rustdoc -D warnings)
- cargo test -p campion-machine-scheduling --features generators --locked passed
- cargo clippy -p campion-machine-scheduling --lib without features was clean
