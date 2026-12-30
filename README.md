<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/campion-logo-light.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/campion-logo-dark.svg">
    <img alt="Campion — a faceted red campion flower" src="assets/campion-logo-dark.svg" width="420">
  </picture>
</p>

# Campion

Campion is a Rust library for combinatorial algorithms and solvers, with Python
and C++ bindings. The name is a meadow flower and a backronym:
**C**ombinatorial **A**lgorithms, **M**odels, **P**roofs, **I**nference,
**O**ptimisation and **N**etworks.

Campion is at an early stage (`0.0.0`, unpublished) and has no stable API yet.
Every algorithm's maturity is tracked in [`algorithms.toml`](algorithms.toml),
and the [documentation index](docs/README.md) is the starting point for reading
the repository.

## Solve and check

Send two units along a single arc. The solver returns the flow and the node
potentials. The checker verifies feasibility and optimality and returns the
total cost.

```rust
use campion::flow::{Arc, FlowOutcome, Network, ssp};
use campion::graph::Digraph;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let graph = Digraph::from_edges(2, &[0], &[1])?;
    let arc = Arc { lower: 0, capacity: 3, cost: 4_i64 };
    let network = Network::new(graph, vec![2, -2], vec![arc])?;
    let FlowOutcome::Optimal(solution) = ssp::solve(&network)? else {
        panic!("this network has enough capacity");
    };
    assert_eq!(network.check_optimal(&solution), Ok(8));
    Ok(())
}
```

## Choosing a solver

- **Paths.** Use breadth-first search for unit lengths, Dijkstra for
  nonnegative lengths and topological order for a directed acyclic graph.
  Bellman–Ford handles signed lengths and detects reachable negative cycles.
  For many point-to-point queries on a fixed road network, consider
  preprocessing a contraction hierarchy.
- **Matching.** Use maximum matching to pair as many vertices as possible,
  assignment to minimise the cost of a pairing, and stable matching when
  participants rank partners. For quotas and supplies, use minimum-cost flow.
  When a network changes, `SspWorkspace::reoptimise` can reuse the previous flow.
- **Discrete choices.** For costs on individual choices and pairs of choices,
  start with PBQP's exact `DFS_BAB_WDEG_EDAC_LAP` preset, or
  `DFS_BAB_WDEG_EDAC` for lexicographic or `f64` costs. For maximum clique, use
  branch and bound. Reserve exhaustive search for checking small examples.
- **Clustering.** Use the exact one-dimensional algorithm for scalar k-means.
  For vectors, Lloyd and Hamerly give local solutions. DBSCAN finds dense
  regions and can leave isolated points unassigned.

The [algorithm guide](docs/algorithms/README.md) lists the available
interfaces, assumptions and checks for each solver.

## Problem families

| Crate | Scope | Algorithm pages |
|---|---|---|
| `crates/campion-pbqp` | Partitioned Boolean Quadratic Programming (exact, heuristic, local search, fusion, proofs) | [PBQP](docs/algorithms/README.md#pbqp) |
| `crates/campion-graph` | Immutable graphs/digraphs and polynomial graph algorithms (spanning trees, flows, cuts, matching, assignment, connectivity, decompositions) | [Graphs](docs/algorithms/README.md#graphs) |
| `crates/campion-path-search` | Shortest and longest paths, contraction hierarchies, and minimum mean/ratio cycles | [Path search](docs/algorithms/README.md#path-search) |
| `crates/campion-flow` | Minimum-cost flow, transportation, b-matching, and Chinese postman | [Minimum-cost flow](docs/algorithms/README.md#minimum-cost-flow) |
| `crates/campion-network` | Distances, centralities (PageRank, eigenvector, Katz, HITS, betweenness, closeness), and Louvain/Leiden communities | [Network analysis](docs/algorithms/README.md#network-analysis) |
| `crates/campion-clique` | Maximum clique, maximum independent set, and minimum vertex cover | [Clique, independent set and vertex cover](docs/algorithms/README.md#clique-independent-set-and-vertex-cover) |
| `crates/campion-clustering` | k-means (Lloyd, Hamerly, mini-batch, e-means, 1-D exact), k-medoids, k-center, DBSCAN, and hierarchical linkage | [Clustering](docs/algorithms/README.md#clustering) |
| `crates/campion-project-scheduling` | Critical path method (CPM), simple temporal networks (STN), and RCPSP | [Project scheduling](docs/algorithms/README.md#project-scheduling) |
| `crates/campion-machine-scheduling` | Single-machine, parallel-machine, and fixed-interval scheduling | [Machine scheduling](docs/algorithms/README.md#machine-scheduling) |
| `crates/campion-shop-scheduling` | Flow-, job- and open-shop model, checker, file formats, disjunctive-graph evaluator, Johnson's rule for F2‖Cmax, NEH for F\|prmu\|Cmax, Giffler and Thompson's algorithm, shifting bottleneck and tabu search with N5 for J‖Cmax, and an experimental brute-force oracle | [Shop scheduling](docs/algorithms/README.md#shop-scheduling) |
| `crates/campion-resource-constrained-path` | Elementary resource-constrained shortest paths by forward and bidirectional labelling, with optional bucket screening (experimental) | None yet |
| `crates/campion-stable-matching` | Stable marriage, hospitals/residents, optimal stable marriage, and stable roommates | [Stable matching](docs/algorithms/README.md#stable-matching) |

## Foundations, tools and bindings

| Path | Role |
|---|---|
| `crates/campion-core` | Shared vocabulary: `Cost`, `Lex`, `Outcome`, `Limits`, `SolutionChecker` |
| `crates/campion-geometry` | Exact 2-D predicates (points, boxes, segments) and packed R-tree ([guide](docs/geometry.md)) |
| `crates/campion-linear` | Exact integer linear algebra: fraction-free Gauss-Jordan elimination |
| `crates/campion-proof` | VeriPB 3.0 OPB model and proof-step writers |
| `crates/campion-random` | Seeded `SplitMix64` generator shared by instance generators |
| `crates/campion` | Facade re-exporting each family behind a Cargo feature |
| `crates/campion-runner` | Uniform solver adapter trait and versioned JSON run record |
| `crates/campion-cli` | The `campion` command-line tool |
| `crates/campion-bench` | Benchmark runner over TOML manifests in `benchmarks/` |
| `crates/campion-testkit` | Shared differential-testing and proptest helpers (development only) |
| `bindings/python` | PyO3 extension (`campion._campion`) and typed `campion` package ([README](bindings/python/README.md)) |
| `bindings/cpp` | Diplomat bridge (`campion-ffi`), C++23 headers, and CMake package ([README](bindings/cpp/README.md)) |

## Documentation

- [Documentation index](docs/README.md) — entry point to all guides and format specs
- [Architecture](docs/architecture.md) — crate layers, bindings, maturity gates, proofs, and vallmo boundary
- [Family conventions & embedding](docs/conventions.md) — API rules, embeddable workspaces, and witnesses
- [Testing & benchmarking](docs/testing-and-benchmarking.md) — Tier 1/2 checks, VeriPB, and `campion-bench` manifests
- [Algorithm index](docs/algorithms/README.md) — every algorithm page with CLI, Rust, Python, and C++ examples
- [Architecture decision records](docs/adr/README.md) — short records for workspace decisions

Other directories: `benchmarks/` holds TOML instance manifests and Tier 2
cross-check scripts; `assets/` holds the logo and icons; `site/` holds the
reference landing page at [zayenz.se/campion](https://zayenz.se/campion/);
`.zdev/` holds durable planning areas and tasks (`zdev status`).

## Development

Development requires Rust 1.100 or newer, [uv](https://docs.astral.sh/uv/),
[just](https://just.systems/), CMake 3.22 or newer, and a C++23 compiler. `uv`
installs the pinned Python tools, including `clang-format` and `clang-tidy`.

```sh
just check        # everything CI checks (Rust, Python, C++)
just rust         # cargo fmt, Clippy, tests, and docs
just python       # build the PyO3 extension, then ruff, ty, and pytest
just cpp          # CMake build, CTest, clang-format, clang-tidy, header check, and archive test
just cpp-archive  # build a prebuilt C++ archive for this host in target/archive
just fmt          # format Rust, Python, and C++ sources
```

After changing the C++ bridge in `bindings/cpp/src`, run `just ffi-generate` to
regenerate the committed Diplomat headers in `bindings/cpp/include/campion`.

C++ projects can embed `bindings/cpp` with `add_subdirectory` (requires Rust) or
unpack a prebuilt archive, add it to `CMAKE_PREFIX_PATH`, and call
`find_package(Campion)` to link `Campion::campion` without Rust.

## License

Campion is dual-licensed under [MIT](LICENSE-MIT) or
[Apache-2.0](LICENSE-APACHE), at your option.
