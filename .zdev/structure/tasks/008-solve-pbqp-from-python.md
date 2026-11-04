+++
schema_version = 1
id = "structure-008"
key = "python"
area = "structure"
status = "open"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["structure-007"]
+++
# Solve PBQP from Python

## Outcome

`campion.pbqp` builds a graph and solves it with the brute-force solver from typed Python, returning a result with status, assignment, cost and lower bound.

## Context

Read "Bindings" in `docs/architecture.md`, ADR 0003, and D13 in `.zdev/pbqp/brief.md`. The extension is `bindings/python`. Keep `.pyi` stubs in step, as `AGENTS.md` requires. D13 chooses `i64` or `f64` by NumPy dtype and defines the infinity for each. Add to the smoke test; the version check stays.

## Boundaries

- Cover build, solve and result. Callbacks, assumptions and warm start wait for S2.
- Test API semantics and not solver correctness.

## Done when

- [ ] A pytest solves the same fixture as the CLI test and gets the same status and cost, for `int64` and `float64` arrays.
- [ ] Tests cover forbidden costs for both cost types, using `campion.pbqp.INF` and `math.inf`, assignment and lower-bound access, and typed builder errors.
- [ ] An infeasible graph returns the infeasible status.
- [ ] `ty` and `ruff` pass on the stubs and package.

## Validation

- Run `just python`.
- Run `just check`.
