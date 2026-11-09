+++
schema_version = 1
id = "pbqp-030"
key = "exact-bindings"
area = "pbqp"
status = "done"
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

- [x] Python `solve` accepts the exact configuration with `time_limit`, `assumptions`, `warm_start`, `on_solution` and `on_bound`, and the result carries the lower bound.
- [x] A Python test raises from a callback and sees the exception propagate without deadlock.
- [x] The C++ API offers the same, with closures for the callbacks, and a ctest exercises them.
- [x] The `.pyi` stubs and the generated C++ headers match the extension.

## Validation

- Run `just check`.
- Run `just ffi-check`.

## Result

Python and C++ run pbqp.dfs_bab with time limits, assumptions, warm start and solution and bound callbacks, and report the lower bound but not the certificate (D9). Rust: public exact::Observer<C> (on_solution, on_bound returning ControlFlow; Break stops before the next node, a finished search keeps its proof) and exact::solve_observed taking O: ?Sized for dyn use (D6); internal search events stay crate-private, an ObserverAdapter forwards only solutions and bounds. Python: solve(graph, 'dfs_bab', time_limit=, assumptions=[Assign|Remove], warm_start=, on_solution=, on_bound=); callbacks reacquire the GIL inside py.detach and a raised exception stops the solve and is re-raised. C++: solve_exact with Assumption/AssumptionKind, closures on the calling thread (assignment as uint64_t span; closures cannot stop the solve), Config::DfsBab and three new SolveError values; headers regenerated. Docs: a Bindings section on the algorithm page; limit and f64 bound-repeat wording made precise.

Validation:

- just check (rust, python 503 tests with ruff and ty, cpp ctest 6/6, clang-tidy, archive); just ffi-check; just msrv
- after doc-only corrections: just rust, just python cpp, just ffi-generate and ffi-check clean
- zdev check pbqp; git diff --check
- verifier gpt-6.1-sol: review found final-node stop wording and f64 bound repeats (doc fixes), recheck passed both and found the binding time-limit wording, fixed by the coordinator
