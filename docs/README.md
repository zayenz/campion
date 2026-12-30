# Campion documentation

Start with [the architecture](architecture.md) for how the workspace is layered,
then follow the guide for what you are doing:

| Guide | What it covers |
|---|---|
| [Architecture](architecture.md) | Purpose, crate layers, `campion-core`, bindings, maturity gates, proofs, and the boundary with vallmo |
| [Family conventions & embedding](conventions.md) | Family crate layout, Cargo features, API rules, embeddable workspaces and witnesses, cancellation, and known deviations |
| [Testing & benchmarking](testing-and-benchmarking.md) | Tier 1 and Tier 2 tests, external cross-checks, VeriPB proof checks, and the `campion-bench` manifest format |
| [Algorithm index](algorithms/README.md) | Every algorithm page by family, with CLI, Rust, Python, and C++ usage and benchmark figures |
| [PBQP exact techniques](algorithms/pbqp-exact-techniques.md) | Propagation, search strategies, bounds, and experimental configurations of `campion-pbqp::exact` |
| [Geometry](geometry.md) | Exact 2-D predicates, coordinate bounds, and the packed R-tree in `campion-geometry` |
| [Decision records](adr/README.md) | Short records explaining why the workspace is structured the way it is |

## Bindings

- [Python bindings](../bindings/python/README.md) (`campion`, PyO3 extension and typed wrappers)
- [C++ bindings](../bindings/cpp/README.md) (`Campion::campion`, Diplomat-generated C++23 headers and CMake package)

## Instance formats

Campion reads standard text formats through [Gecode Iris](https://github.com/Gecode/iris),
with `.iris` reader specs in each family crate's `formats/` directory. The
native formats defined by Campion have their own specifications beside their
reader specs, as does OpenGM's binary format:

- [`.pbqp`](../crates/campion-pbqp/formats/pbqp.md) — Partitioned Boolean Quadratic Programming
- [`.h5`](../crates/campion-pbqp/formats/opengm.md) — OpenGM models of order 2 in HDF5, read as PBQP
- [`.project`](../crates/campion-project-scheduling/formats/project.md) — project scheduling (CPM, STN, RCPSP)
- [`.machine`](../crates/campion-machine-scheduling/formats/machine.md) — machine scheduling
- [`.intervals`](../crates/campion-machine-scheduling/formats/intervals.md) — fixed-interval scheduling
- [`.shop`](../crates/campion-shop-scheduling/formats/shop.md) — flow-, job- and open-shop scheduling

## Foundation crates without standalone guides

- `campion-linear` (exact fraction-free Gauss-Jordan elimination over sparse integer systems) is documented in its crate rustdoc (`cargo doc --open -p campion-linear`).
- `campion-proof` (VeriPB 3.0 OPB and proof writers) and `campion-random` (`SplitMix64`) are documented in their crate rustdoc.
