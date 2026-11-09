+++
schema_version = 1
id = "pbqp-022"
key = "heuristic-bindings"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "core"
blocked_by = ["pbqp-021"]
+++
# Expose the heuristic solver in Python and C++

## Outcome

Python's `campion.pbqp.solve` and the C++ API run the promoted heuristic configurations, with the same result semantics as Rust.

## Context

D13 in `.zdev/pbqp/brief.md` sets the binding shape. Python's `solve` takes `config=` with only `"brute_force"` (`bindings/python/campion/pbqp.py`, `bindings/python/src/pbqp.rs`); C++ goes through the Diplomat bridge in `bindings/cpp/src/pbqp.rs`. AGENTS.md: keep the `.pyi` stubs in step, regenerate headers with `just ffi-generate` and commit them, and add `campion-pbqp` features only as the bindings need them.

## Boundaries

- Bindings tests cover API semantics only and do not repeat solver correctness (Testing in the brief).

## Done when

- [x] Python `solve(graph, config=...)` accepts the three configurations for int64 and float64 graphs and returns the status, assignment, cost and statistics.
- [x] The C++ API offers the same configurations, and a ctest exercises one.
- [x] The `.pyi` stubs and the generated C++ headers match the extension.

## Validation

- Run `just check`.
- Run `just ffi-check`.

## Result

Expose rn_llvm, rn_early_llvm and rn_early_ratio through Python solve(config=...) for int64 and float64 graphs and as C++ Config variants, reusing the existing result conversion; stubs and generated headers updated.

Validation:

- just check (Rust, 491 Python tests, 6 ctests), just ffi-check and git diff --check passed; independent Codex verifier PASS.
