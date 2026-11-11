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
- Cost scaling (CS2 style) is later work, not in this area's first tasks.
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
  only. The total cost uses checked integer products of flow and cost;
  with `f64` costs a non-finite total is an error.
- **Negative costs.** SSP saturates every finite-capacity negative-cost arc up
  front and adjusts the supplies. Bellman-Ford over the whole residual graph
  then cancels each negative cycle that contains a finite-capacity arc, until
  it finds initial potentials or a negative cycle of infinite-capacity arcs
  only, which with a feasible base flow certifies unboundedness.
- **Unbounded networks** (decided 2026-11-11). The library returns a distinct
  unbounded outcome with its certificate. `campion_core::Status` is not
  extended: the runner adapter and the `campion flow` command report an
  unbounded network as an error, with the exit code and JSON error shape of
  invalid input. Manifests hold no unbounded instances.
- **Builders.** Transportation is balanced and met exactly (unbalanced input is
  an error). b-matching is perfect: each node's degree is exactly b(v).
  Semi-assignment assigns each row exactly once, within column quotas.
- **Solver ids.** `flow.ssp`, `flow.network_simplex`, `flow.brute_force`
  (oracle) and `flow.chinese_postman`.
- **Recorded cost.** The total flow cost.
- **Network simplex** uses Block Search pivoting, which is LEMON's default and
  "most efficient and robust".
- **Embedding.** SSP keeps a reusable workspace and accepts a warm start from
  the previous potentials, for vallmo's cost-GCC.
- **Conventions.** The graph brief's "Settled decisions" apply where they
  concern a family: maturity straight to preview, one manifest per solver,
  `known.optimum` only, the command line, ties, limits and licences.
- **Publishing.** The crate stays `publish = false` until its first algorithm
  reaches preview.

## Open questions

None at creation.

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
