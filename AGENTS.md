# Repository guidance

## Keep changes simple

Prefer the simplest design that serves a concrete need. Every abstraction,
crate and test should earn its maintenance cost; tests check public behaviour
rather than mirror the implementation. When the right amount is unclear, ask
the user in plain language.

## Project context

Campion is a Rust library for combinatorial algorithms and solvers, with
Python and C++ bindings. The workspace is still a skeleton: `campion-core`,
`campion-python` and `campion-ffi` hold placeholder APIs that the overall
structure plan will reshape.

- `campion-python` builds the `campion._campion` extension with PyO3 and
  maturin. The typed Python package lives in `python/campion`. Keep the
  `.pyi` stubs in step with the extension.
- `campion-ffi` is a Diplomat bridge. Diplomat generates the C ABI and the
  header-only C++ API in `cpp/include/campion`. Treat those headers as build
  output: change the bridge, then run `just ffi-generate` and commit both.
  The `diplomat_version` in the `justfile` must match the crate's `diplomat`
  dependency.
- `cpp/CMakeLists.txt` builds the static library through Corrosion and exports
  `Campion::campion` (C++23).
- All crates, the Python package and the C++ project share the workspace
  version in `Cargo.toml`.

## Work and validation

Durable work lives in `.zdev/`. Use the zdev workflow for zdev tasks, run
`zdev check --format json` after changing zdev records, and leave generated
`TASKS.md` files to zdev.

For code changes, run `just check`; `just rust`, `just python` and `just cpp`
check one language each, and `just fmt` formats all three. For documentation
and metadata changes, `git diff --check` is sufficient. Keep `Cargo.lock` and
`uv.lock` tracked.

## Releases

This is a personal hobby project with no established external dependents.
A bug fixed in a follow-up release is an acceptable trade-off. Keep release
work proportionate to that context: successful CI and the normal publishing
commands are sufficient release assurance. Extra validation needs a concrete
failure, known defect or explicit user request.
