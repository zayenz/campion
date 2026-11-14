<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/campion-logo-light.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/campion-logo-dark.svg">
    <img alt="Campion — a faceted red campion flower" src="assets/campion-logo-dark.svg" width="420">
  </picture>
</p>

# Campion

Campion is a Rust library for developing combinatorial algorithms and solvers,
with Python and C++ bindings. The name is a meadow flower and a backronym:
**C**ombinatorial **A**lgorithms, **M**odels, **P**roofs, **I**nference,
**O**ptimisation and **N**etworks.

Campion covers combinatorial optimisation, graphs and inference, and later
proofs. The first family is Partitioned Boolean Quadratic Programming (PBQP).

Campion is at an early stage and has no stable API yet. Its algorithms at
preview maturity are the
[PBQP brute-force solver](docs/algorithms/pbqp-brute-force.md), the minimum
spanning forests of [Kruskal](docs/algorithms/graph-kruskal.md),
[Filter-Kruskal](docs/algorithms/graph-filter-kruskal.md) and
[Prim](docs/algorithms/graph-prim.md), [Dinic](docs/algorithms/graph-dinic.md)
maximum flow, the [Stoer-Wagner](docs/algorithms/graph-stoer-wagner.md) global
minimum cut, the [Gusfield cut tree](docs/algorithms/graph-cut-tree.md),
[Hopcroft-Karp](docs/algorithms/graph-hopcroft-karp.md) bipartite matching,
[minimum-cost assignment](docs/algorithms/graph-assignment.md),
[Edmonds'](docs/algorithms/graph-edmonds.md) maximum matching,
[weighted matching](docs/algorithms/graph-weighted-blossom.md) on general graphs,
[strongly connected components](docs/algorithms/graph-scc.md), the
[minimum arborescence](docs/algorithms/graph-arborescence.md), the
[degeneracy order](docs/algorithms/graph-degeneracy.md),
[DSATUR colouring](docs/algorithms/graph-dsatur.md),
[chordal recognition](docs/algorithms/graph-chordal.md), the min-fill and min-degree
[tree decompositions](docs/algorithms/graph-tree-decomposition.md), and the shortest
paths of [Dijkstra](docs/algorithms/path-search-dijkstra.md),
[Bellman-Ford](docs/algorithms/path-search-bellman-ford.md),
[DAG paths](docs/algorithms/path-search-dag-paths.md),
[Floyd-Warshall](docs/algorithms/path-search-floyd-warshall.md),
[Johnson](docs/algorithms/path-search-johnson.md) and
[contraction hierarchies](docs/algorithms/path-search-contraction-hierarchy.md), and the
[minimum mean](docs/algorithms/path-search-min-mean-cycle.md) and
[minimum ratio](docs/algorithms/path-search-min-ratio-cycle.md) cycles, and the
minimum-cost flows of [successive shortest paths](docs/algorithms/flow-ssp.md) and
[network simplex](docs/algorithms/flow-network-simplex.md) and the
[Chinese postman](docs/algorithms/flow-chinese-postman.md).

## Layout

| Path | Contents |
| --- | --- |
| `crates/campion` | Facade that re-exports each family behind a Cargo feature |
| `crates/campion-bench` | The `campion-bench` benchmark harness |
| `crates/campion-cli` | The `campion` binary |
| `crates/campion-clique` | Maximum clique, independent set and vertex cover (unpublished) |
| `crates/campion-clustering` | k-means clustering of points (unpublished) |
| `crates/campion-core` | Rust core library |
| `crates/campion-flow` | Minimum-cost flow on `campion-graph` digraphs |
| `crates/campion-graph` | Graph data structures and graph algorithms |
| `crates/campion-machine-scheduling` | Single-machine, parallel-machine and fixed-interval scheduling (unpublished) |
| `crates/campion-path-search` | Shortest paths on `campion-graph` graphs |
| `crates/campion-pbqp` | PBQP model and builder |
| `crates/campion-project-scheduling` | CPM, temporal networks and RCPSP (unpublished) |
| `crates/campion-proof` | VeriPB proof logging: OPB models and proof steps |
| `crates/campion-runner` | Uniform solver runner and JSON run record |
| `crates/campion-testkit` | Unpublished test helpers shared by the families |
| `bindings/python` | PyO3 extension (`campion-python`) and the typed `campion` Python package |
| `bindings/cpp` | Diplomat bridge (`campion-ffi`), generated header-only C++ API and CMake project |
| `benchmarks/` | Instance manifests for `campion-bench` |
| `docs/` | [Architecture](docs/architecture.md), [decision records](docs/adr/README.md) and algorithm pages in `docs/algorithms/` |
| `.zdev/` | Briefs and tasks, starting with the PBQP solver plan |
| `assets/` | Logo, icons and social preview |
| `site/` | The reference page at [zayenz.se/campion](https://zayenz.se/campion/) |

## Development

Development needs Rust 1.88 or newer, [uv](https://docs.astral.sh/uv/),
[just](https://just.systems/), CMake 3.22 or newer and a C++23 compiler. uv
installs the pinned Python tools, including clang-format and clang-tidy.

```sh
just check        # everything CI checks
just rust         # cargo fmt, Clippy, tests and docs
just python       # build the extension in place, then ruff, ty and pytest
just cpp          # CMake build, CTest, clang-format, clang-tidy, header check and archive test
just cpp-archive  # build the prebuilt C++ archive for this host in target/archive
just fmt          # format Rust, Python and C++ sources
```

The C++ headers in `bindings/cpp/include/campion` are generated by Diplomat
from the `campion-ffi` bridge in `bindings/cpp/src`. Run `just ffi-generate` after changing the bridge.

C++ projects can add the `bindings/cpp` directory with `add_subdirectory` and link
`Campion::campion`. That route needs Rust. Without Rust, unpack a prebuilt archive,
add it to `CMAKE_PREFIX_PATH` and call `find_package(Campion)` to get the same target.

## License

Campion is dual-licensed under [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
