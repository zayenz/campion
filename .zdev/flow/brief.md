# Minimum-cost flow

This brief records the plan agreed with the user on 2026-11-11, from the
algorithm roadmap in [roadmap.md](../_notes/roadmap-2026-11.md). It is the
authoritative synthesis for the area.

## Objective

Add `campion-flow`, a family crate for minimum-cost flow on `campion-graph`
digraphs.

Observable success:

- From Rust, a caller builds a network with supplies, lower and upper
  capacities and costs. It gets an optimal flow, or an infeasibility or
  unboundedness witness, from successive shortest paths (SSP) or from network
  simplex.
- Transportation, bipartite b-matching and semi-assignment problems have
  builders over that model.
- The Chinese postman problem is solved on directed and undirected graphs.
- `campion flow …` reads DIMACS `p min` files. Each solver is a preview
  algorithm with a manifest, a documentation page and Python and C++ bindings.
- Every result is checked by an independent checker from its certificate, and
  agrees with a brute-force oracle on small instances, with the other solver,
  and with NetworkX `network_simplex` (Tier 2).

## Boundaries and non-goals

- Integer costs and capacities first (`i64`). f64 is allowed for SSP only, and
  network simplex stays integer-only.
- No cycle cancelling or capacity scaling as public solvers. Both are dominated:
  capacity scaling is about 10× slower than SSP on NETGEN instances (Király and
  Kovács). Cycle cancelling may serve as the oracle.
- Cost scaling (Goldberg-Tarjan with partial augment-relabel, CS2 style) is not
  planned. It is reconsidered only if the comparison of SSP and network simplex on
  the same networks shows large sparse cases that defeat both, and that is recorded
  here as a decision, not opened as a task (decided 2026-12-12 after the external
  review). Cost scaling is not reconsidered (decided 2026-12-23): on the largest
  sparse networks, network simplex took 1.14 to 1.54 times the time of OR-Tools'
  cost-scaling solver on `netgen-20000-100000-1` and less than it on the long
  grid `gridgen-8x512-1` and on `goto-64x64-8-1`, well below the threshold of
  10 times in all three runs or the manifests' 60-second limit.
- Multicommodity and generalised flows are out of scope.
- Feasible circulations and b-flows without costs belong to `campion-graph`
  (graph stage G11). This crate may reuse them for its feasibility phase.

## Terms and settled decisions

- **Crate.** `campion-flow` is a family. It depends on `campion-graph` and may
  depend on `campion-path-search`. ADR 0014, amended 2026-11-11, gives the
  reason: the crate has its own model, supplies and format.
- **Model.** A `Network` over a `Digraph`: an arc has a lower bound, an upper
  capacity (∞ allowed) and a cost. A node has a supply (positive) or demand
  (negative). Supplies must sum to zero, or the builder returns an error.
- **Certificates.**
  - Optimality: node potentials π with non-negative reduced cost on every
    residual arc.
  - Infeasibility: a node set S whose net demand exceeds what can enter it,
    as a Hoffman/Gale cut that accounts for lower bounds:
    −supply(S) > Σ upper(arcs entering S) − Σ lower(arcs leaving S).
  - Unboundedness: a feasible base flow plus a negative-cost cycle of arcs with
    infinite capacity. A cycle alone is not enough, because the network may
    also be infeasible.

  The checker verifies each one without trusting the solver.
- **Overflow and numbers.** Follow the graph brief: totals are checked on
  entry, and nothing saturates silently. Capacities, lower bounds and supplies
  are `i64`. Costs are generic over `Cost`; `f64` costs are allowed for SSP
  only. With `i64` costs the total cost is a checked `i128` dot product of
  flows and costs, narrowed to a finite `i64` once at the end, never to
  `i64::MAX`, the infinity of `Cost`; a single arc's product may exceed `i64`
  when the total fits (decided 2026-12-12 after the external review). With
  `f64` costs the products are summed in ascending edge id order and a
  non-finite partial result is an error; that order does not change.
- **Negative costs.** SSP saturates every finite-capacity negative-cost arc up
  front and adjusts the supplies. Bellman-Ford over the whole residual graph
  then cancels each negative cycle that contains a finite-capacity arc, until
  it finds initial potentials or a negative cycle of infinite-capacity arcs
  only, which with a feasible base flow certifies unboundedness.
- **Unbounded networks** (decided 2026-11-11, revised 2026-12-12 after the
  external review, carried out 2026-12-23). The library returns a distinct
  unbounded outcome with its certificate, and `FlowOutcome` stays the library
  API. `campion_core::Status` and `Outcome` are not extended, so no
  finite-domain search gains an unbounded case. Since run-record schema
  version 5, the runner adapters record an unbounded network with the status
  `unknown`, because it has no optimum, and the record's family-owned
  `evidence` of the kind `unbounded_cycle`; an infeasible network has the
  status `infeasible` and the evidence kind `infeasible_cut`. Every record of
  either names the kind, so that a reader tells an unbounded network from a run
  that stopped without a proof. `campion flow min-cost` exits with code 5 for
  an unbounded network, while malformed input stays a read error with code 1.
  campion-bench reports an unbounded run as a contradiction of an optimum or a
  best known value. Manifests hold no unbounded instances.
- **Run-record evidence** (decided 2026-12-12 after the external review,
  extended 2026-12-23). One option asks for the proof of every outcome:
  `record_evidence = "true"` in the solver configuration, selected by
  `record_evidence(true)` on `Ssp` and `NetworkSimplex` and by
  `--record-evidence` on `campion flow min-cost`, following the PBQP adapters'
  `record_certificate`. An optimal run then keeps its potentials as the
  witness, an infeasible run the Hoffman cut as the evidence's payload, and an
  unbounded run the feasible base flow and the cycle together, since the cycle
  alone proves nothing. Default records keep no potentials, cut or cycle.
- **Builders.** Transportation is balanced and met exactly (unbalanced input is
  an error). b-matching is perfect: each node's degree is exactly b(v).
  Semi-assignment assigns each row exactly once, within column quotas.
- **Solver ids.** `flow.ssp`, `flow.network_simplex`, `flow.brute_force`
  (oracle) and `flow.chinese_postman`.
- **Recorded cost.** The total flow cost.
- **Network simplex** uses Block Search pivoting, which is LEMON's default and
  "most efficient and robust".
- **Embedding.** SSP keeps a reusable workspace and accepts a warm start from
  the previous potentials, for vallmo's cost-GCC. `SspWorkspace::reoptimise`
  re-solves from the held flows and potentials, and Python and C++ expose it
  too: each call passes the changed arrays, and the handle keeps only the
  solver's state (decided 2026-12-12 after the external review).
- **Solver internals stay specialised.** SSP keeps its residual-specific
  Dijkstra with several sources, potentials, implicit reverse arcs and early
  deficit termination, its feasibility phases, and the split from
  `campion-graph`'s circulation. Generalising `campion-path-search` to serve it
  would complicate a stable hot loop (decided 2026-12-12 after the external
  review).
- **Solver choice** (decided 2026-12-23, from the comparison in
  [flow-ssp.md](../../docs/algorithms/flow-ssp.md#compared-with-network-simplex-and-or-tools)).
  Both solvers ran on the union of their manifests, with GRIDGEN-like grids and
  GOTO-like tori, cold and in a repeated cost-GCC sequence, against OR-Tools.
  Prefer:
  - one-off sparse NETGEN-like networks: network simplex, 3 to 9 times faster
    than SSP; OR-Tools was 1.4 times faster than it on 20,000 nodes and
    100,000 arcs;
  - small or dense networks: network simplex, 2 times faster on 20 nodes and
    20 to 25 times on 100 arcs per node;
  - grids and other networks of large diameter: network simplex, about 10
    times faster;
  - adversarial supplies that need many augmentations (GOTO): network simplex,
    5 times faster at 8 arcs per node and 25 times at 32;
  - repeated small changes, as in a cost-GCC propagator:
    `SspWorkspace::reoptimise`, 4 to 5 times faster than network simplex from
    scratch and 18 to 31 times faster than a cold SSP solve, with about one
    augmentation per change;
  - `f64` costs: SSP, the only solver that takes them.

  The CLI default stays SSP. The comparison ran under heavy load, a 1-minute
  load average of 95 to 332 on 10 cores. Its evidence is that every run's
  median paired ratio lay on the same side of 1 in three runs, not the
  absolute times, and a quiet re-run could refine these thresholds.
- **Conventions.** The graph brief's "Settled decisions" apply where they
  concern a family: maturity straight to preview, one manifest per solver,
  `known.optimum` only, the command line, ties, limits and licences.
- **Publishing.** The crate stays `publish = false` until its first algorithm
  reaches preview.

## Order

Decided 2026-12-12 after the external review:

1. Sum the integer objective once in `i128` (top priority: the checker
   refuses feasible flows whose arc products overflow).
2. Record optimal potentials as an opt-in witness, and expose
   `reoptimise` to Python and C++.
3. Compare SSP and network simplex on the same networks.
4. Carry the infeasible cut and unboundedness through the run record, after
   the structure area's run-record schema change (structure-033). Done at
   schema version 5.

`flow-012` (`BipartiteOutcome`) is opportunistic, low priority.

## Open questions

None.

## Testing

Broader regression coverage, as in the graph brief, because the risk is a
silently wrong optimum:

- checkers tested against deliberately wrong results;
- each solver against the brute-force oracle on small generated networks;
- SSP and network simplex against each other;
- property tests over permuted arcs;
- a counting-allocator test for the SSP workspace;
- Tier 2 NetworkX and OR-tools cross-checks through `just crosscheck`.

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Sources

- [flows-and-cuts.md](../graph/background/flows-and-cuts.md): the min-cost flow
  section and its algorithm tiers.
- Király and Kovács, "Efficient implementations of minimum-cost flow
  algorithms", https://arxiv.org/abs/1207.6381. SSP wins when few augmentations
  are needed; network simplex is fastest on small and dense networks.
- LEMON `network_simplex.h` for the pivot rules.
- DIMACS NETGEN, GRIDGEN and GOTO generators for benchmark instances.
