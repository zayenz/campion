# Path search

The user asked for this crate on 2026-11-05, as the first group of graph
algorithms that deserves a crate of its own
([ADR 0014](../../docs/adr/0014-graph-algorithms-in-a-foundation-crate.md)). The
`graph` area's [brief](../graph/brief.md) holds the representation and the
shared decisions, which apply here too. Read it first.

## Objective

Add `campion-path-search`, a family crate on `campion-graph` for single-source
and all-pairs shortest paths, longest paths in DAGs and contraction hierarchies.

Observable success:

- From Rust, a caller gets shortest paths from Dijkstra or Bellman-Ford, shortest
  and longest paths in a DAG, all-pairs distances, and fast repeated queries
  through a contraction hierarchy.
- Each is a preview algorithm, reached as `campion path-search …`, measured on a
  benchmark manifest and documented.
- Every result can be checked without trusting the algorithm. Distances come
  with potentials, and a negative cycle comes as a witness.
- Python and C++ users reach the same algorithms with the same results.

## Boundaries and non-goals

- This area owns `campion-path-search`. It uses `Digraph`, `Graph`, the DIMACS
  `p sp` reader and the heap from `campion-graph`, and does not change them
  except to fix a defect or expose what a task needs.
- The longest path here is the DAG case. A general longest simple path is
  NP-hard and needs an exact solver, which is a separate decision.
- Resource-constrained shortest path has a model of its own and is a separate
  family. Its solvers and informational comparison against ESPPRC are planned
  in the [resource-constrained-path area](../resource-constrained-path/brief.md).

## Algorithm set

| Stage | Contents |
|---|---|
| P0: crate | `campion-path-search`, Dijkstra (4-ary heap, lazy deletion), path checker, oracle, command and manifest |
| P1: negative weights | Bellman-Ford with potentials or a negative cycle |
| P2: DAGs | Shortest and longest paths in topological order |
| P3: all pairs | Floyd-Warshall for dense graphs, Johnson for sparse ones |
| P4: contraction hierarchies | Preprocessing and bidirectional query |
| Promotion | Measured figures; raises each solver's registry entry, added at experimental when the solver landed, to preview |
| P5: reach | Python and C++ bindings |

Later, when a consumer asks: A*, bidirectional Dijkstra as a public algorithm,
and Yen's k-shortest paths. SPFA and Fibonacci heaps are excluded, because they
give no practical gain over the chosen forms.

## Settled decisions

The `graph` brief's decisions on maturity, publishing, modes, benchmarks, recorded
cost, witnesses, infinity, overflow, limits, ties and licences apply. Results are
recorded by one promotion task for this area. The crate's oracles sit at
`campion_path_search::brute_force`. The crate has `publish = false` until
`promote-paths`, and the command line depends on it, so a crates.io release also
waits for that task. Solver ids are
`path-search.brute_force`, `path-search.dijkstra`, `path-search.bellman_ford`,
`path-search.dag_paths`, `path-search.floyd_warshall`, `path-search.johnson` and
`path-search.contraction_hierarchy`. In this crate an infinite weight means an absent
arc, and an unreachable node has infinite distance. `Cost` has no negative
infinity, so an unreachable node in a longest-path result is `None`.

Contraction hierarchies were a likely exclusion in the research, as a routing
engine rather than a solver. The user wants them, so that verdict no longer
stands. The first version is static: changing weights means rebuilding.

## Additions (2026-11-11)

The roadmap note [roadmap-2026-11.md](../_notes/roadmap-2026-11.md), section 4,
adds three groups to this crate:

- **Minimum mean and minimum ratio cycle.** Howard's policy iteration, which
  Dasdan et al. (DAC 1999) found fastest, with Karp's O(nm) algorithm as the
  oracle. The certificate is a cycle of mean μ plus potentials showing that the
  weights minus μ have no negative cycle, checked with the existing Bellman-Ford
  checker. Ids `path-search.min_mean_cycle` and `path-search.min_ratio_cycle`.
  Scheduling uses it for cyclic throughput bounds, and it gives parity with
  Boost and LEMON.
  - The exact rational mean stays in the library result. The run record holds
    it rounded half-to-even to six decimal digits through the runner's
    `digits` scaling, and manifest values come from Karp's oracle rounded the
    same way (decided 2026-11-11).
  - Ratio cycles take non-negative integer transit times, and every cycle must
    have positive total transit; a zero-transit cycle is an error.
- **Girth.** BFS from every node, with a shortest cycle as witness. A building
  block with no registry entry.
- **Point-to-point and alternatives, lower priority.** A* with a caller
  heuristic, bidirectional Dijkstra, and Yen's k-shortest simple paths over
  banned-edge masks. Ids `path-search.astar`, `path-search.bidirectional` and
  `path-search.yen`. A* and bidirectional Dijkstra are checked against Dijkstra.
  A* accepts consistent heuristics only, checks every arc before searching and
  returns an error when one is not;
  the command's default heuristic is zero.
  Yen is checked against brute-force path enumeration.

Eccentricity and diameter belong to the `network` area. The Chinese postman
belongs to the `flow` area.

## Testing

Broader regression coverage, as in the `graph` brief. Each algorithm tests
public behaviour against a brute-force oracle on small generated instances and
against a second algorithm: Dijkstra with Bellman-Ford, DAG paths with
Bellman-Ford, all-pairs with repeated Dijkstra, and contraction hierarchy
queries with Dijkstra.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Background

- [algorithm-catalogue.md](../graph/background/algorithm-catalogue.md): shortest
  path verdicts, generators, formats and benchmark sets.
- [representation.md](../graph/background/representation.md): the graph types and
  workspaces this crate builds on, and notes on `fast_paths`.
