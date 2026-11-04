# 0013. Repository layout

## Status

Accepted, 2026-11-04.

## Context

The layout should separate the library crates from the binding layers
([Repository layout](../architecture.md#repository-layout)).

## Decision

Rust library and tool crates live in `crates/`. The bindings live in
`bindings/python/` (the crate `campion-python` and the package `campion`)
and `bindings/cpp/` (the crate `campion-ffi`, the generated headers and the
CMake package). `pyproject.toml` stays at the repository root. The names are
`campion-<name>` for crates, `campion::<family>` in the facade,
`campion.<family>` in Python, `campion/<family>/` for C++ headers and
`Campion::campion` for the CMake target.

## Consequences

The workspace skeleton's binding crates move from `crates/` and the top-level
`python/` and `cpp/` directories into `bindings/`. A trial of this layout
passed the Diplomat header check, the CMake and ctest build, `maturin
develop` with pytest, and a wheel built from the sdist.

## Alternatives considered

Binding crates in `crates/` with top-level `python/` and `cpp/`, as in
Zirium and the skeleton; and a flat layout without `crates/`.
