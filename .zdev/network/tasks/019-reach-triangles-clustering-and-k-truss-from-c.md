+++
schema_version = 1
id = "network-019"
key = "graph-measures-cpp"
area = "network"
status = "done"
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

- [x] Each measure has a ctest on a committed fixture, and a CLI test asserts the same expected result.
- [x] Rational results arrive as exact numerator and denominator, and the generated headers are committed.
- [x] The pages gain C++ sections.

## Validation

- Run `just check`.

## Result

Expose triangle counts, clustering and truss decomposition to C++ on Graph and Digraph, with exact int64 clustering ratios, panic guards, tests against the CLI fixtures and C++ doc sections.

Validation:

- just check passed: Rust fmt, clippy, tests and docs, Python checks, ffi-check with regenerated headers, cmake/ctest 11/11 including campion_measures, clang-format, clang-tidy and the archive consumer test.
