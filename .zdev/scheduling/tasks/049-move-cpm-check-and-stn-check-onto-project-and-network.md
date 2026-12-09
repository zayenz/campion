+++
schema_version = 1
id = "scheduling-049"
key = "project-scheduling-check-methods"
area = "scheduling"
status = "open"
complexity = "routine"
afk = true
priority = "normal"
blocked_by = []
+++
# Move cpm::check and stn::check onto Project and Network

## Outcome

CPM and STN result checking is invoked as methods on the model types (Project and Network) rather than free functions cpm::check and stn::check.

## Context

docs/conventions.md notes that campion_project_scheduling::cpm::check (crates/campion-project-scheduling/src/cpm.rs) and stn::check (crates/campion-project-scheduling/src/stn.rs) are free functions instead of methods on their model types, deviating from the workspace convention.

## Boundaries

- Update Rust callers, bindings, CLI, tests, algorithm docs, and docs/conventions.md.
- Do not alter CPM or STN verification logic or error types.

## Done when

- [ ] Project/Network expose check methods replacing free cpm::check and stn::check functions.
- [ ] All tests, docs, CLI, and bindings compile and pass.
- [ ] docs/conventions.md removes the cpm::check and stn::check deviation.

## Validation

- cargo test -p campion-project-scheduling --locked
- just check
