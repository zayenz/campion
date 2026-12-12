+++
schema_version = 1
id = "pbqp-093"
key = "opengm-input"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "low"
slice = "later"
blocked_by = ["pbqp-049", "pbqp-090", "pbqp-142"]
+++
# Read OpenGM order-2 HDF5 instances in Rust

Parked: the external review of 2026-12-12 proposes closing this task, because the OpenGM order-2 sets are also published as UAI in evalgm's `CVPR/CVPR_uai.tar.xz` ([instances-and-formats.md](../background/instances-and-formats.md)), so no instance is reachable only through HDF5. Closing it would reverse the user decision of 2026-11-10 that Campion reads `.h5` directly, so the user decides. Reconsider when pbqp-142 (revisit parked pbqp tasks) asks the user, or when a needed OpenGM instance turns out to exist only as HDF5.

## Outcome

campion-pbqp reads order-2 OpenGM `.h5` models directly, so the CLI, Python and C++ open them, libhdf5 is a documented system build dependency of the library, the wheels and the C++ package, and a manifest runs a set of OpenGM instances with toulbar2 cross-checks.

## Context

User decision, 2026-11-10: Campion reads OpenGM order-2 `.h5` files with a Rust HDF5 reader, and libhdf5 becomes a system build dependency of the library and the wheels, rather than converting offline. The Objective in `brief.md` lists OpenGM order-2 families on the pairwise track, and D8 defers OpenGM hdf5 to S7; [instances-and-formats.md](../background/instances-and-formats.md) lists the families. `docs/architecture.md` (Instance formats) says Campion reads text formats through Iris and hand-writes binary formats in the family crate, but no reader yet needs a C library, so the dependency is an exception to record there. Use a maintained Rust HDF5 binding, pinned, and record why it was chosen. The reader goes through the existing formats module (`crates/campion-pbqp/src/formats.rs`, pbqp-004 to pbqp-008). CI (`.github/workflows/ci.yml`, Ubuntu runners) and the maturin wheel build (`bindings/python`) must find libhdf5, and the C++ package built through Corrosion (`bindings/cpp/CMakeLists.txt`) must link it for its consumers. Manifests follow `docs/architecture.md` (Benchmarking). It waits for S5b to finish (s5b-promote), as D14's order requires. Read the [later slice](../slices/later.md).

## Boundaries

- Non-pairwise models and unsupported OpenGM function types are rejected with a typed error (Boundaries in `brief.md`).
- No other format changes; text formats keep going through Iris.

## Done when

- [ ] `campion pbqp solve` and `convert` open order-2 OpenGM `.h5` files, and the Python and C++ instance readers accept them, with tests on a small fixture comparing against a hand-built instance and covering the typed rejections.
- [ ] `docs/architecture.md` (Instance formats) records the exception: OpenGM is read through libhdf5, a system build dependency, by the user's decision of 2026-11-10; the developer setup states how to install libhdf5 on macOS and Linux.
- [ ] Every CI job that builds campion-pbqp installs libhdf5 and passes; the wheel build links it and either bundles it in the wheel or documents that users install it, and a wheel installed in a clean environment opens the fixture; the exported `Campion::campion` target links libhdf5 and a ctest opens the fixture.
- [ ] A manifest of OpenGM order-2 instances exists, and the toulbar2 cross-check agrees on every proven optimum.

## Validation

- Run `just check`, and `just crosscheck-toulbar2` on the new manifest.
- Confirm CI passes on the pushed branch, and install a built wheel in a clean virtual environment.
