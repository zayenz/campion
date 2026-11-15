# Repository guidance

## Keep changes simple

Prefer the simplest design that serves a concrete need. Every abstraction,
crate and test should earn its maintenance cost; tests check public behaviour
rather than mirror the implementation. When the right amount is unclear, ask
the user in plain language.

## Project context

Campion is a Rust library for combinatorial algorithms and solvers, with
Python and C++ bindings. The workspace holds `campion-core`, the foundation
crates `campion-graph` and `campion-proof`, one crate per problem family (such
as `campion-pbqp`, `campion-path-search` and `campion-flow`), the
`campion-runner`, `campion-cli` and `campion-bench` tools, the `campion` facade
and the bindings; `docs/architecture.md` lists them all. Its decisions are in
`docs/adr/`; follow both when adding crates. `algorithms.toml` records each
solver's maturity: a task that makes a solver runnable adds its entry at
experimental, and this overrides older task or brief text that leaves the entry
to a promotion task. Run `zdev status` to see the zdev areas and their plans.

- `campion-python` builds the `campion._campion` extension with PyO3 and
  maturin from `bindings/python`. The typed Python package lives in
  `bindings/python/campion`. Keep the `.pyi` stubs in step with the extension.
- `campion-ffi` in `bindings/cpp` is a Diplomat bridge. Diplomat generates the
  C ABI and the header-only C++ API in `bindings/cpp/include/campion`. Treat
  those headers as build output: change the bridge, then run
  `just ffi-generate` and commit both. The `diplomat_version` in the `justfile`
  must match the crate's `diplomat` dependency.
- `bindings/cpp/CMakeLists.txt` builds the static library through Corrosion
  and exports `Campion::campion` (C++23).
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
