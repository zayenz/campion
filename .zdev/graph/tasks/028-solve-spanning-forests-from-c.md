+++
schema_version = 1
id = "graph-028"
key = "cpp-graph"
area = "graph"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["graph-009"]
+++
# Solve spanning forests from C++

## Outcome

`campion/graph` in C++ builds a `Graph` from spans and returns a minimum spanning forest, with the same result as Rust.

## Context

Follow `bindings/cpp/src/pbqp.rs`, then run `just ffi-generate` and commit the headers. Read section 8 of [representation.md](../background/representation.md). `Graph` is opaque, weights arrive as `&[i64]` or `&[f64]` in suffixed functions, and results are written to a caller span or borrowed, because Diplomat's C++ backend has no owned slices at this version.

## Done when

- [ ] A ctest builds a graph from spans and gets the expected edges for both cost types.
- [ ] An out-of-range endpoint and a weight span of the wrong length each return an error result.
- [ ] The same committed fixture and expected result are asserted by a CLI test and by this binding's test.
- [ ] The generated headers are committed.

## Validation

- Run `just check`.
