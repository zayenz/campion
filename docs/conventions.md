# Family conventions and embedding

This document states the rules shared by problem-family crates, the contract for
embeddable solver workspaces, and the existing deviations from those rules.

## Family crate layout

A family crate is named `campion-<problem>` (for example `campion-pbqp`). It
contains:

- the model and its builder API;
- its solvers, one module each, with concrete idiomatic APIs that use
  `campion-core` vocabulary (there is no generic `Solver` trait);
- solution checking for its model;
- readers for text instance formats through Iris, and hand-written writers;
- an exhaustive brute-force oracle for small instances;
- instance generators;
- its `campion-runner` adapter;
- speculative algorithms in an `experimental` module, when it has any.

### Cargo features

A family crate declares only the features that gate code in that crate:

| Feature | Enables | Default |
|---|---|---|
| `formats` | Iris readers and hand-written writers | yes |
| `runner` | The `campion-runner` adapter | no |
| `generators` | Instance generators shared by tests and benchmarks | no |
| `proof` | Proof logging through `campion-proof` | no |
| `experimental` | The `experimental` module | no |

## Family API conventions

New family crates and solvers follow these rules:

- **Entry points.** A solver module exposes a free `solve(&instance, ...)`.
  Where a family covers several distinct problems, a descriptive verb replaces
  `solve`, such as `flow::maximum_flow` in `campion-graph` or
  `dijkstra::shortest_paths` in `campion-path-search`.
- **Workspaces.** An embeddable algorithm also provides an `XWorkspace` type
  whose solving method uses the same verb, such as `FlowWorkspace::maximum_flow`
  beside `flow::maximum_flow` and `SspWorkspace::solve` beside `ssp::solve`.
- **Polynomial algorithms** run to completion and take no `Limits`. They return
  a family outcome enum whose variants carry their certificates, such as
  `FlowOutcome` in `campion-flow`.
- **Search and heuristic solvers** take `Limits` and return `campion_core::Report`.
  Each names the work unit that its node limit caps, as [Work limits](#work-limits)
  describes.
- **Checks** are methods `model.check_<certificate>()` on the model beside its
  `SolutionChecker` implementation, such as `Instance::check_cut` for maximum flow.
  `campion-network` implements no `SolutionChecker`, because its results are
  summaries such as scores, a diameter or a residual, not an assignment with an
  objective. Its checks are the methods on `distance::Instance` and
  `pagerank::Links` that the workspace table below names.
- **Settings** live in a struct named `Options`. A family whose settings
  values are named preset configurations with registry ids may call the type
  `Config` instead, as `campion-pbqp` does: `heuristic::Config` and
  `exact::Config` map named constants to ids with `Config::id` and
  `Config::from_id`, and the `heuristic::beam`, `local_search`, `lns` and
  `fusion` `Config` types configure registered solver ids.
- **Solver ids** follow `<family>.<algorithm>` (for example `flow.ssp`), where
  `<family>` is the crate name without `campion-`. Four families use a shorter
  slug, and these slugs are stable: `stable` for `campion-stable-matching`,
  `project` for `campion-project-scheduling`, `machine` for
  `campion-machine-scheduling` and `shop` for `campion-shop-scheduling`. Renaming them would change every manifest, run
  record and comparison script without changing a result. A solver gets a new
  id when its algorithm or its result contract changes, not when its family
  slug would.
- **Cost roles.** A runner adapter whose recorded cost condenses a result that
  has no objective, such as a count, a sum of distances or an iteration count,
  returns `CostRole::Summary` from `Adapter::cost_role` and declares
  `Direction::Minimise`. Its library function keeps its own outcome; the run
  record shows an optimal summary as feasible, without a bound, and its
  manifests hold regression values only.

## Work limits

`Limits::nodes` is a reproducible cap on work, and `Statistics::nodes` counts the
same unit the cap counts. [ADR 0017](adr/0017-a-work-unit-behind-limits-nodes.md)
records the decision.

- **The unit is per algorithm**, and the algorithm's documentation names it: one
  search node for a branch and bound or DFS, one completed Lloyd or Hamerly
  iteration, one training batch, one FasterPAM pass, one local-search move or tabu
  iteration, one decoded schedule or activity list.
- **The tighter cap applies.** When an algorithm also has its own maximum, such as
  `max_iterations` in its `Options`, it stops at whichever of that and
  `Limits::nodes` comes first. Convergence and training parameters stay in
  `Options`; `campion-core` has no separate iteration limit.
- **A zero budget** may return a checked witness the algorithm already has, such as
  a greedy incumbent or the initial medoids; otherwise the outcome is `Unknown`.
- **Run to completion or refuse.** An algorithm with no meaningful partial output,
  such as a polynomial algorithm or a constructive rule, runs to completion and says
  so. A time limit does not stop it, and its runner adapter refuses a node limit
  with an `unsupported_option` refusal rather than ignore it. That refusal is the
  default of `campion_runner::Adapter::check_limits`; an adapter whose solver counts
  work overrides it to accept the limit and names the unit there.

## Cancellation

A caller stops a running solve from another thread with a
`campion_core::Cancellation`, which sits beside `Limits` so that `Limits`
stays small and `Copy`.

- **The handle is shared.** Every clone of a `Cancellation` shares one atomic
  flag. The caller keeps one clone and calls `cancel()` from any thread; once
  cancelled, a handle stays cancelled.
- **It enters through per-solve inputs.** A family passes the handle in an
  input struct it already has, rather than in a new overload of each entry
  point. Solver internals poll the borrowed `CancelSignal`, which is `Copy`,
  and never clone the handle per node.
- **A cancelled solve ends as a reached limit would.** A solver checks the
  signal where it checks its time limit, so a cancelled solve returns only
  complete, checked incumbents, `Feasible` or `Unknown`, and claims
  `Optimal` or `Infeasible` only if its search had finished. Its stop reason
  is `StopReason::External`, which run records write as `external_stop`.
- **Libraries install no signal handlers.** A program that wants Ctrl-C to
  stop a solve installs its own handler and cancels the handle from it.

These solvers honour the handle:

| Family | Solvers | Rust | Python | C++ |
|---|---|---|---|---|
| PBQP | Exact and portfolio solves, including `proof::solve_exact` and its variants | `exact::Inputs::cancellation` | `pbqp.solve(..., cancellation=)` for the exact configs | `pbqp::solve_exact(graph, config, cancellation, ...)` |

The other PBQP entry points do not take the handle. `lns::solve`,
`local_search::solve`, `fusion::solve`, `brute_force::solve`,
`proof::solve_lns` and `proof::solve_fusion` take a bare `Limits` and no
per-solve inputs, so a handle would need a new overload on each, and no caller
has asked for one. `heuristic::solve`, RN, `heuristic::beam::solve`, beam RN,
and `exact::root_bound` run to completion. Inside a portfolio, PBQP's primal workers do honour
the handle, through the portfolio's own checks.

A family adds the handle only when a caller asks for it, under these rules:

- Louvain and Leiden keep the last consistent partition of the original graph,
  with its exact quality, at a pass boundary.
- An expensive enumerator may take a caller's stop callback instead, where a
  prefix of its output means something.
- A polynomial operation with no partial result runs to completion, as
  [Work limits](#work-limits) requires for a time limit.

## Embedding in other solvers

Algorithms meant for reuse inside another solver's inner loop — such as
matching, flows, linear elimination, and PBQP bounds inside vallmo propagators —
expose embeddable APIs:

- reusable workspaces with no heap allocation per call once warmed up;
- incremental updates where the algorithm supports them;
- deterministic results;
- no global mutable state;
- a witness for each answer that a host can check or turn into an explanation,
  such as an infeasibility cut or optimality duals, because a
  lazy-clause-generation host needs an explanation for every inference.

### Existing workspaces and witnesses

A **Gap** marks a workspace that currently returns its answer without a witness
or independent checker.

| Workspace | Crate | Infeasibility witness | Optimality witness |
|---|---|---|---|
| `MatchingWorkspace` (Hopcroft-Karp) | `campion-graph` | Hall set of a free node (`hall_set`, `check_hall_set`) | König cover (`cover`, `check_cover`) |
| `GeneralMatchingWorkspace` (Edmonds) | `campion-graph` | Not applicable | Gallai-Edmonds barrier (`barrier`, `check_barrier`) |
| `WeightedMatchingWorkspace` (blossom) | `campion-graph` | Not applicable | Duals (`duals`, or `write_duals` into a reused `FlatDuals` without allocating) and, for maximum cardinality, a barrier |
| `AssignmentWorkspace`, `DenseAssignmentWorkspace` | `campion-graph` | Violator set (`violator`, `check_violator`) | Potentials (`check_potentials`) |
| `FlowWorkspace` (Dinic) | `campion-graph` | Path of infinite arcs (`infinite_path`, `check_path`) | Minimum cuts (`closest_to_source`, `closest_to_sink`, `check_cut`) |
| `PushRelabelWorkspace` | `campion-graph` | Path of infinite arcs (`infinite_path`, `check_path`) | Minimum cuts (`closest_to_source`, `closest_to_sink`, `check_cut`) |
| `CirculationWorkspace` | `campion-graph` | Barrier (`barrier`, `check_barrier`) | Not applicable; a flow (`check_flow`), and a separating set for each edge it reports fixed (`separating_set`) |
| `SccWorkspace` | `campion-graph` | Cycle against a topological order (`cycle`, `check_cycle`) | Gap for the components |
| `DecompositionWorkspace` (Dulmage-Mendelsohn) | `campion-graph` | Not applicable | Gap |
| `TriangleWorkspace` | `campion-graph` | Not applicable | Gap |
| `TrussWorkspace` | `campion-graph` | Not applicable | Peeling order (`order`, `check_decomposition`) |
| `BfsWorkspace` | `campion-graph` | Not applicable | Gap |
| `EliminationWorkspace` | `campion-linear` | Integer row multipliers for a rational inconsistency (`explain`, `System::check_multipliers`); gap for no integer solution | Not applicable |
| `DijkstraWorkspace` | `campion-path-search` | Negative edge, returned as an error | Distances and parents (`check_shortest_paths`) |
| `QueryWorkspace` (contraction hierarchy) | `campion-path-search` | Unreachable set from an opt-in Dijkstra search of the original graph (`search_evidence`, `Instance::check_point_to_point`) | Potential from the same opt-in search (`search_evidence`, `Instance::check_point_to_point`); `check_query` is a Dijkstra cross-check |
| `AStarWorkspace`, `BidirectionalWorkspace` | `campion-path-search` | Unreachable set (`write_evidence`, `Instance::check_point_to_point`) | Potential (`write_evidence`, `Instance::check_point_to_point`) |
| `DifferenceConstraints` | `campion-path-search` | Negative cycle through the rejected constraint (`Addition::Rejected`) | Feasible potentials (`potentials`); a path of older constraints that bounds a difference (`bounded_path`, `check_bounded_path`) |
| `SspWorkspace` | `campion-flow` | Infeasible cut (`check_infeasible`); negative cycle when unbounded (`check_unbounded`) | Potentials (`check_optimal`) |
| `PageRankWorkspace` | `campion-network` | Not applicable | Residual error bound (`Links::check_pagerank`) |
| `KatzWorkspace` | `campion-network` | Not applicable | Residual error bound (`Links::check_katz`) |
| `EigenvectorWorkspace` | `campion-network` | Not applicable | Residual and normalisation, not an error bound on the scores (`Links::check_eigenvector`) |
| `DiameterWorkspace` | `campion-network` | Not applicable | Bound log, or a search from every node of a digraph (`distance::Instance::check_diameter`) |
| `EccentricityWorkspace` | `campion-network` | Not applicable | Every eccentricity, by Takes-Kosters bounds from the searched sources and a search from each node they leave open (`distance::Instance::check_eccentricities`) |
| `ClosenessWorkspace` | `campion-network` | Not applicable | Recomputation, not a certificate: every value from Floyd-Warshall distances (`distance::Instance::check_closeness`) |
| `BetweennessWorkspace` | `campion-network` | Not applicable | Recomputation, not a certificate: every value from all-pairs distances and checked path counts (`distance::Instance::check_betweenness`) |
| `HitsWorkspace` | `campion-network` | Not applicable | Residuals of both eigen-equations (`Links::check_hits`) |
| `LouvainWorkspace` | `campion-network` | Not applicable | Not applicable (heuristic; tests check post-conditions) |
| `LeidenWorkspace` | `campion-network` | Not applicable | Not applicable (heuristic; tests check post-conditions) |
| `LabellingWorkspace`, `BidirectionalWorkspace` | `campion-resource-constrained-path` | Gap | Gap: the checker confirms a path's feasibility and cost, not its optimality |
| `DisjunctiveGraph` | `campion-shop-scheduling` | Gap: a cycle is reported without its operations (the checker's `start_times` names one for complete orders) | Critical path (`critical_path`): tight operations whose lengths add up to the makespan |

## Known deviations

Early families were written before these conventions were recorded. These
deviations remain in the codebase:

- **Free check functions:** `contraction_hierarchy::check_query` in
  `campion-path-search`, a Dijkstra cross-check, is a free function rather than
  a method on the instance or model.
- **Heuristics without `Limits`:** `campion-network::louvain` and
  `campion-network::leiden` run to completion without taking `Limits` and return
  `Communities` with an exact `i128` quality; their runner adapters report
  `Feasible` and refuse a node limit. Leiden's refinement draws with `f64`
  `exp`, so a seed repeats on one platform but not necessarily across platforms.

## Deliberate exceptions

- **Exact `i64` closure:** `campion-graph::closure` takes `i64` weights rather
  than being generic over `Cost`. `maximum_weight_closure` refuses weights of
  magnitude `i64::MAX` and relies on the flow range rule that four times the
  total weight magnitude stays below `i64::MAX`, and `densest_subgraph` scales
  node and edge counts into integral weights and compares cut values exactly;
  a generic signature would not carry these arguments, and floating-point
  weights would break the exact comparison. Revisit this when a second caller
  needs another numeric type.
- **No default features in `campion-path-search`:** its `formats` feature is
  off by default on purpose. `campion-flow`, `campion-project-scheduling`,
  `campion-network`, the `campion` facade and the Python and C++ bindings
  depend on it with default features, and a default `formats` would pull Iris
  and `campion-graph/formats` into each of them. Before `formats` can become a
  default, each of those consumers must set `default-features = false` on its
  `campion-path-search` dependency and enable the features it needs.

## Parallel code

[ADR 0015](adr/0015-parallelism-policy.md) sets the rules for all parallel code
and accepts two designs: rayon in a pool the caller supplies for data-parallel
work, and scoped threads with an explicit worker count for searches.
