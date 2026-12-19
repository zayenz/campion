+++
schema_version = 1
id = "resource-constrained-path-001"
key = "simple"
area = "resource-constrained-path"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Add a simple exact elementary resource-constrained path solver

## Outcome

Rust callers can model elementary resource-constrained shortest paths on a fixed graph with fixed resources, solve them exactly by forward labelling, reprice the arc costs and solve again, and check any returned path.

## Context

Read `brief.md` first; its "Labelling rules" section is authoritative for dominance, bounds, arithmetic and status, and this task implements it. Then read `docs/architecture.md` for family conventions, `crates/campion-graph/src/lib.rs` for `Digraph` and edge ids, `crates/campion-path-search/src/single_source.rs` for how a sibling family validates weights and states its range rule, and `crates/campion-core/src/solve.rs` for `Limits`, `Report` and outcomes. The family does not exist yet. This solver is the reference that the bidirectional solver (resource-constrained-path-002) and the benchmark (resource-constrained-path-003) are compared against, so keep it simple. The baseline follows Feillet, Dejax, Gendreau and Gueguen, "An exact algorithm for the elementary shortest path problem with resource constraints", Networks 44 (2004).

Shape the instance as the external review of 2026-12-12 (section 4D) proposed:

- The topology (`Digraph`, source, sink) and the resource data (non-negative per-arc consumption per resource, an upper budget per resource) are validated once. Signed `i64` arc costs are replaceable, so a pricing loop reprices and solves again without rebuilding the instance.
- Labels live in a reusable arena; each holds its cost, its resource use, its visited set, its parent label index and the edge id it arrived by. Each node keeps a simple list of nondominated labels. A label dominated later stays in the arena while a live label descends from it, so every path can be reconstructed.
- Visited sets are one machine word when the graph has at most 64 nodes and a flat slice of words otherwise. Add the second form only if the tests or the caller need graphs that large.
- Before labelling, compute by reverse search the minimum consumption from each node to the sink, per resource; cache it on the instance so that repricing reuses it. A label whose use plus that minimum exceeds a budget in any resource is dead.
- The cost bound for pruning against the incumbent is objective-dependent and recomputed on repricing. Start with the weak bound: the sum of all negative arc costs, each counted once, since an elementary path uses each arc at most once. A stronger candidate is a reverse Bellman–Ford over paths of at most h = n − |visited| arcs; capping the arc count keeps it finite with negative cycles. It costs O(nm) time and an O(n²) table, so keep it only if a measurement on the oracle and seeded cases shows it saves labels; record the measurement in the task result either way.

## Boundaries

- Rust family crate and minimal workspace and facade integration only. Bidirectional search, resource buckets and the ESPPRC comparison are later tasks.
- No bindings, promotion, generic resource-extension framework or proof logging.
- No runner adapter is required. If this task adds one, it also adds the solver's `algorithms.toml` entry at experimental (ADR 0006, AGENTS.md).

## Done when

- [x] A validated instance holds the graph, source, sink and non-negative additive resources with budgets; signed `i64` costs can be replaced between solves without rebuilding it, and the cached reverse resource minima are reused after repricing.
- [x] A checker verifies a returned path's endpoints, arc connectivity by edge id, elementarity, resource use within every budget and recomputed cost, with checked sums that never saturate.
- [x] The forward labelling solver applies the brief's dominance rule (cost, each resource, visited(A) ⊆ visited(B)), keeps the ancestors of live labels, prunes with the reverse resource minima and the documented cost bound, and adds no bound it cannot justify for signed costs.
- [x] A completed solve reports optimal or infeasible; a solve stopped by `Limits` reports that it was interrupted, with the best complete path found if any, and never reports the cheapest queued prefix as a lower bound.
- [x] An independent exhaustive oracle agrees with the solver on optimal cost or infeasibility on small seeded graphs, including the brief's testing cases: competing visited sets where cost and resources alone would prune wrongly, a negative last arc, negative costs, zero resource increments, parallel arcs, infeasible budgets and interrupted search.
- [x] The result records whether the hop-capped reverse Bellman–Ford bound was kept, with the label counts that decided it.
- [x] A documented Rust example models, solves, reprices, solves again and checks a path.

## Validation

- Run `just check`.
- Run the documented example and the oracle comparisons.

## Result

New crate campion-resource-constrained-path (publish = false, off-by-default facade feature): a validated Instance with replaceable costs and cached reverse resource minima, an independent SolutionChecker, a topology-only brute-force oracle, and FIFO forward labelling with full dominance (cost, resources, visited subset) and a signed-cost bound. Hop-bound decision: kept the hop-capped walk bound max(negative cost sum, least walk to the sink in n - |visited| edges); labels extended on 500 seeds fell from 1088 to 688 (never worse; ~80% from reachability). Graphs capped at 64 nodes; task 003 will need a multiword visited set. No runner adapter, so no algorithms.toml entry.

Validation:

- just check (implementer); cargo test/clippy/doc for the crate and facade doctests, registry test, fmt, git diff --check (verifier); verifier stress run of 180,000 solves against the oracle; independent verifier PASS.
