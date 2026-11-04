+++
schema_version = 1
id = "structure-009"
key = "cpp"
area = "structure"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["structure-007"]
+++
# Solve PBQP from C++

## Outcome

C++ code builds a graph and solves it with the brute-force solver through generated headers under `campion/pbqp/`, linking `Campion::campion`.

## Context

Read "Bindings" in `docs/architecture.md`, ADR 0004 and D13 in `.zdev/pbqp/brief.md`. Change the bridge in `bindings/cpp/src` and run `just ffi-generate` as part of this task, committing the headers. Fix generics to `i64` and `f64` at the boundary. Also answer open question 4 in the PBQP brief, on Diplomat 0.17 callback support, and record the finding there.

## Boundaries

- Cover build, solve and result. Observers wait for S2.
- Test API semantics and not solver correctness.

## Done when

- [ ] A ctest solves the same fixture as the CLI test and gets the same status and cost, for `i64` and `f64`.
- [ ] Tests cover forbidden costs, assignment and lower-bound access, and typed builder errors.
- [ ] An infeasible graph returns the infeasible status through a result type and not an exception.
- [ ] Panics at the boundary are returned as errors.
- [ ] `just ffi-check` passes.
- [ ] The PBQP brief records what Diplomat 0.17 supports for callbacks.

## Validation

- Run `just cpp`.
- Run `just check`.
