+++
schema_version = 1
id = "clique-011"
key = "cpp"
area = "clique"
status = "done"
complexity = "standard"
afk = true
blocked_by = ["clique-009"]
+++
# Reach the clique solvers from C++

## Outcome

Every preview solver in campion-clique is available from `campion/clique` on the same opaque graphs, with the same results and statuses as Rust.

## Context

Follow the `campion/path_search` bridge (path-search-008) in `bindings/cpp`. Diplomat generates the headers: change the bridge, run `just ffi-generate` and commit both.

## Boundaries

- Proof logging is not exposed here.

## Done when

- [x] Each solver has a ctest on a committed fixture, including a node limit giving `Feasible`, and a CLI test asserts the same expected result.
- [x] The generated headers are committed and `just ffi-check` passes.

## Validation

- Run `just check`.

## Result

Bridged max_clique, max_independent_set and min_vertex_cover to C++ through Diplomat, returning status, ascending nodes and statistics or InvalidTimeLimit, ComponentTooLarge and Panic errors, with the campion_clique CTest and C++ sections in the algorithm docs.

Validation:

- just check passed (Rust tests, ruff, 609 pytest tests, 8/8 CTest tests including campion_clique, ffi-check, clang-format, clang-tidy, consumer build)
- Independent verification against snapshot W8424e0c15ffec34a passed with no findings
