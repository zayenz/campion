+++
schema_version = 1
id = "pbqp-030"
key = "exact-bindings"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "exact"
blocked_by = ["pbqp-029", "pbqp-022"]
+++
# Expose the exact solver in Python and C++

## Outcome

Python and C++ run the exact solver with time limits, assumptions, warm start and solution and bound callbacks, and report its lower bound.

## Context

D6 and D13 in `.zdev/pbqp/brief.md` set the API shape, and open question 4 lists what Diplomat closures can do: C++ `on_solution` and `on_bound` are closures that run on the calling thread and receive the assignment as `&[u32]` or `&[u64]`. Python callbacks go through a D6 dyn observer adapter; the solve runs inside `py.detach`, so each callback must reacquire the GIL. Bindings report the lower bound and not the certificate (D9). Follow the binding changes of the heuristic-bindings task; AGENTS.md: keep the `.pyi` stubs in step and regenerate and commit the C++ headers.

## Boundaries

- Bindings tests cover API semantics only and do not repeat solver correctness.

## Done when

- [ ] Python `solve` accepts the exact configuration with `time_limit`, `assumptions`, `warm_start`, `on_solution` and `on_bound`, and the result carries the lower bound.
- [ ] A Python test raises from a callback and sees the exception propagate without deadlock.
- [ ] The C++ API offers the same, with closures for the callbacks, and a ctest exercises them.
- [ ] The `.pyi` stubs and the generated C++ headers match the extension.

## Validation

- Run `just check`.
- Run `just ffi-check`.
