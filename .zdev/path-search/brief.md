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
  with potentials, and a negative cycle comes as a witness. A point-to-point
  answer is checked on `single_source::Instance<i64>` against a potential or an
  unreachable set, in one linear scan; A* and bidirectional Dijkstra produce
  that evidence on request. A contraction hierarchy answer is cross-checked
  against Dijkstra, and gets evidence only from an opt-in search on the
  original graph, because the hierarchy's upward labels do not bound every
  original arc (decided 2026-12-12 after the external review).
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

The range rule in `single_source` bounds scalar weights by their largest
magnitude. It does not bound the trailing priorities of a lexicographic
(`Lex`) weight, and `Lex` clamps trailing overflow in release builds, which gave
a wrong shortest path that its own check accepted. Path search therefore
refuses vector weights at the instance boundary with a typed error, unless a
per-component range rule is proved for every sum; scalar costs keep the
current rule (decided 2026-12-12 after the external review).

The crate's `formats` feature is opt-in, unlike the family default in
`docs/conventions.md`. `campion-flow`, `campion-project-scheduling` and
`campion-network` depend on this crate with default features, so a default
`formats` would pull Iris readers into all of them. Keep the lean default and
record it as a known deviation; changing it requires those consumers to
disable defaults first (decided 2026-12-12 after the external review).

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
  `path-search.yen`. A* and bidirectional Dijkstra answers are checked with
  the evidence they produce, as the objective says.
  A* accepts consistent heuristics only, checks every arc before searching and
  returns an error when one is not;
  the command's default heuristic is zero.
  Yen is checked against brute-force path enumeration.

Eccentricity and diameter belong to the `network` area. The Chinese postman
belongs to the `flow` area.

## Routing workload

Decided 2026-12-12 after the external review. Point-to-point speed is judged on
repeated queries over the 9th DIMACS Challenge road networks, starting with
Rome99 and one US regional graph, not only on generated grids. Measurements
separate build time, bytes and shortcuts from query latency, report local and
long pairs apart, and compare one reverse Dijkstra with per-pair queries for
batches to one target. A zero A* heuristic measures a Dijkstra baseline, not A*.
After that measurement, repeated A* queries validate a heuristic once, holding
graph, weights and heuristic together, and a small landmark (ALT) experiment
is tried. Contraction hierarchies stay integer-only. Customisable hierarchies
and further preprocessing knobs wait until a workload repays them.

## Difference constraints

`DifferenceConstraints` keeps feasible potentials of a growing system of
x_to − x_from ≤ w with LIFO rollback, exposes its constraint graph and finds a
bounded path among the constraints older than a mark, as a building block for
a host's precedence or difference-logic propagation (path-search-021, 023,
024). Decided 2026-12-12 after the external review:

- It stays separate from project scheduling's batch `stn`, which needs earliest
  times and sometimes the full minimal network; incremental feasibility would
  lose that information.
- A returned path that crosses into a host gets a cheap check (ids below the
  mark, endpoint continuity, a widened weight sum), not extra solver state.
- No general deletion and no UTVPI constraints. A future operation that grows
  the node count or the weight limit must revalidate the existing constraints,
  because both change the admissible range.

## Testing

Broader regression coverage, as in the `graph` brief. Each algorithm tests
public behaviour against a brute-force oracle on small generated instances and
against a second algorithm: Dijkstra with Bellman-Ford, DAG paths with
Bellman-Ford, all-pairs with repeated Dijkstra, and contraction hierarchy
queries with Dijkstra. Point-to-point evidence is tested by passing it through
the instance checker and by tampering with it. The range rule keeps a
regression test of the lexicographic counterexample that runs in release
builds too.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Background

- [algorithm-catalogue.md](../graph/background/algorithm-catalogue.md): shortest
  path verdicts, generators, formats and benchmark sets.
- [representation.md](../graph/background/representation.md): the graph types and
  workspaces this crate builds on, and notes on `fast_paths`.
