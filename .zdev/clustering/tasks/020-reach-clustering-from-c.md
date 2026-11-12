+++
schema_version = 1
id = "clustering-020"
key = "cpp"
area = "clustering"
status = "open"
afk = true
blocked_by = ["clustering-018"]
+++
# Reach clustering from C++

## Outcome

Every preview clustering algorithm is available from `campion/clustering`, with the same results as Rust.

## Context

Follow the `campion/path_search` bridge in `bindings/cpp`. Points and matrices cross the boundary as spans of `float`, `double` or `int64_t` with explicit dimensions; generic types are fixed to concrete ones at the boundary (see "Bindings" in `docs/architecture.md`). Run `just ffi-generate` and commit the headers.

## Done when

- [ ] Each algorithm has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] The generated headers are committed and the header check passes.

## Validation

- Run `just check`.
