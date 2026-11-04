+++
schema_version = 1
id = "structure-010"
key = "cpp-archive"
area = "structure"
status = "open"
complexity = "advanced"
afk = true
priority = "low"
blocked_by = ["structure-009"]
+++
# Build the prebuilt C++ archive

## Outcome

A `just` recipe builds an archive with `include/`, a static library and `lib/cmake/Campion/CampionConfig.cmake`, and a C++ project consumes it with `find_package(Campion)` and no Rust toolchain.

## Context

Read the end of the C++ section under "Bindings" in `docs/architecture.md`. The source build through Corrosion stays available. The static library must link every Rust runtime dependency it needs, so the config file has to export the native libraries that the platform needs.

## Boundaries

- No release workflow and no upload. This builds the archive locally.
- Build for the host platform only.

## Done when

- [ ] A test unpacks the archive and builds and runs a small consumer with `cargo` and `rustc` absent from the path.
- [ ] The consumer solves a graph and prints the expected cost.
- [ ] The archive's CMake package version matches the workspace version.

## Validation

- Run the archive test.
- Run `just cpp`.
