+++
schema_version = 1
id = "scheduling-054"
key = "rcpsp-max-scope"
area = "scheduling"
status = "done"
complexity = "routine"
afk = true
priority = "low"
blocked_by = []
+++
# State that RCPSP/max gets temporal analysis only

## Outcome

The crate, module and binding summaries of `campion-project-scheduling` say that RCPSP/max files are read for temporal analysis (CPM and the temporal-network check) only, and that the schedule-generation schemes, bounds and oracle handle classical RCPSP.

## Context

The brief limits generalised lags to temporal analysis ("Model semantics"), and the schemes refuse any lag below the predecessor's duration. The crate summary still reads "the resource-constrained project scheduling problem (RCPSP), including RCPSP/max" (`crates/campion-project-scheduling/src/lib.rs:1-3`), which suggests that RCPSP/max instances are scheduled with resources. Check also the `description` in `crates/campion-project-scheduling/Cargo.toml`, the module summary in `bindings/python/campion/project_scheduling.py`, its `.pyi` stub, the C++ header comments generated from the bridge, and the crate row in `docs/architecture.md`.

## Boundaries

- Change documentation only.

## Done when

- [x] No crate, module, binding or architecture summary claims RCPSP/max scheduling with resources, and the crate summary names temporal analysis as the RCPSP/max support.

## Validation

- Run `just check`.

## Result

The campion-project-scheduling crate summary and the Python module docstring now say RCPSP/max projects get temporal analysis only: stn analyses their lag networks including cycles, cpm refuses cyclic networks, and the schedule-generation schemes, bounds and oracle handle classical RCPSP.

Validation:

- cargo test -p campion-project-scheduling --locked (incl. doc tests); git diff --check; independent verifier PASS after one wording correction.
