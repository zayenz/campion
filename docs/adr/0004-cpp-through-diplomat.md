# 0004. C++ through one Diplomat bridge

## Status

Accepted, 2026-11-04.

## Context

Likely C++ consumers are constraint solvers in the style of Gecode and tools in
the style of LLVM, whose register allocator uses PBQP. The C++ API must be
simple to consume ([C++](../architecture.md#c)).

## Decision

One unpublished bridge crate, `campion-ffi`, uses Diplomat to generate a C
ABI, a C header and a header-only C++ API, for every family in one library with
a header directory per family. The Diplomat version is pinned and the generated
headers are committed and checked. Panics are caught at the boundary. Generic
APIs are fixed to concrete types at the boundary.

Releases ship prebuilt archives with a CMake package, so that consumers write
`find_package(Campion)` and link `Campion::campion` without a Rust
toolchain. Building from source through Corrosion remains possible.

## Consequences

The C++ API gets RAII handles, spans, optional values and result types without
hand-written wrapper code, over a plain C ABI with no C++ ABI coupling. Diplomat
is before 1.0, so upgrades may change the generated code. A function that
Diplomat cannot express can drop to plain `extern "C"`. One library is also
required because shared types must be one opaque type and because several Rust
static libraries conflict in one program.

## Alternatives considered

- A hand-written C ABI with cbindgen and a hand-written C++ wrapper, as in
  wasmtime and rustls-ffi. The same result for consumers, with more code to
  maintain.
- `cxx`. Consumers would have to compile generated `.cc` files with a
  matching toolchain, it reports errors by throwing exceptions, and several
  Rust static libraries conflict in one program.
- One library per family, which cannot share types.

## Condition to revisit

Diplomat's 1.0 release, or a C++ consumer whose needs Diplomat cannot meet.
