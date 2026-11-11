+++
schema_version = 1
id = "network-019"
key = "graph-measures-cpp"
area = "network"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
blocked_by = ["network-016"]
+++
# Reach triangles, clustering and k-truss from C++

## Outcome

The preview triangle, clustering and k-truss measures are available from `campion/graph`, on the same opaque graphs, with the same results as Rust.

## Context

Follow the existing `campion/graph` bridge in `bindings/cpp/src/graph.rs`. Run `just ffi-generate` and commit the generated headers in `bindings/cpp/include/campion` with the bridge. Bindings expose preview and stable algorithms only, so the building blocks from `simple-view` stay out.

## Done when

- [ ] Each measure has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [ ] Rational results arrive as exact numerator and denominator, and the generated headers are committed.
- [ ] The pages gain C++ sections.

## Validation

- Run `just check`.
