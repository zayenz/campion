+++
schema_version = 1
id = "structure-009"
key = "cpp"
area = "structure"
status = "done"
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

- [x] A ctest solves the same fixture as the CLI test and gets the same status and cost, for `i64` and `f64`.
- [x] Tests cover forbidden costs, assignment and lower-bound access, and typed builder errors.
- [x] An infeasible graph returns the infeasible status through a result type and not an exception.
- [x] Panics at the boundary are returned as errors.
- [x] `just ffi-check` passes.
- [x] The PBQP brief records what Diplomat 0.17 supports for callbacks.

## Validation

- Run `just cpp`.
- Run `just check`.

## Result

C++ now builds i64 and f64 PBQP graphs and solves them with the brute-force solver through generated headers under campion/pbqp/, reading status, assignment, cost, lower bound and statistics. Refusals are typed result errors, and panics in builder and solver calls return as errors. The PBQP brief records what Diplomat 0.17 supports for callbacks.

Validation:

- just cpp, just check, just ffi-check, clippy with panic-injection, just msrv, the 1.88 check with panic-injection, zdev check and git diff --check passed; independent verifier passed on snapshot We65c303bb3538334, including ASan and UBSan and both panic negative controls.
