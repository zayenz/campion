+++
schema_version = 1
id = "clique-011"
key = "cpp"
area = "clique"
status = "open"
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

- [ ] Each solver has a ctest on a committed fixture, including a node limit giving `Feasible`, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed and `just ffi-check` passes.

## Validation

- Run `just check`.
