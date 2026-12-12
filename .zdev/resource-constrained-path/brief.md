# Resource-constrained paths

Agreed with the user on 2026-11-13. This brief is authoritative for the area.

## Objective

Add `campion-resource-constrained-path`, a library family on `campion-graph`
for exact elementary resource-constrained shortest paths (ESPPRC). Deliver a
simple exact solver first, then an exact bidirectional join, then
resource-bucket screening on top of it, and informational benchmarking
afterwards. Benchmarking is supporting work, with no speed target or promotion
task. The order is resource-constrained-path-001 (forward labelling), 002
(bidirectional join), the bucket screening task, and 003 (ESPPRC comparison);
splitting the join from the buckets lets each be measured on its own (decided
2026-12-12 after the external review).

Observable success:

- A Rust caller can find a cheapest source-to-sink path satisfying additive
  resource budgets and visiting each vertex at most once.
- Simple forward labelling, a bidirectional join and bucket screening solve
  the same model, with explicit completion status and checkable solutions.
- An informational comparison covers the Campion algorithms and
  https://github.com/rezamirjaliliphd/ESPPRC under matching supported settings.

## Boundaries and settled decisions

- Use `campion-graph::Digraph`, preserving edge identity for parallel arcs.
  Resource-constrained paths have their own model, separate from
  `campion-path-search` (its brief already reserves this boundary).
- Initial scope: additive nonnegative resource consumptions, upper budgets,
  signed objective costs and elementary paths. Follow `campion-core` cost,
  overflow, limits, cancellation and outcome conventions. Document the
  supported numeric representation and arithmetic guarantees.
- The checker verifies path endpoints, arc connectivity, elementarity,
  resource feasibility and recomputed objective cost. A feasible path alone
  does not certify optimality.
- Dominance must preserve continuation choices: resource/cost comparisons
  alone do not suffice when visited vertices differ. Do not prune a prefix
  just because its cost exceeds the incumbent when signed costs can improve
  its completion. Zero resource increments are allowed; elementarity bounds
  path length even in the presence of negative cycles.
- Repeated solves with changed objective costs are a supported pricing use;
  no generic pricing framework or incremental search-state repair is required.
- Defer time windows, relaxed elementarity, arbitrary resource-extension
  callbacks and SRI floor-cost terms. No master problem, branch-and-price
  framework, CP filtering or proof logging in these tasks.
- Keep this first work focused on Rust APIs. Python/C++ bindings, publication
  and promotion are outside this task split. Reuse existing infrastructure
  where useful without turning benchmark plumbing into a separate project.
- A library-only solver needs no registry entry. A task that gives a solver a
  runner adapter adds its `algorithms.toml` entry at experimental in the same
  task (ADR 0006, AGENTS.md); no promotion campaign follows from that.

## Labelling rules

Decided 2026-12-12 after the external review; every solver in the area follows
them.

- **Instance.** The topology, source, sink and resource data are fixed and
  validated once. Signed `i64` arc costs are replaceable for repricing. Data
  that depends only on resources, such as the minimum consumption to the sink,
  is cached on the instance; data that depends on costs is recomputed after
  repricing.
- **Arithmetic.** Prefix sums of cost and resources are checked and computed
  wide enough to be exact, or refused with a typed error; they never saturate
  or clamp.
- **Labels.** A reusable arena holds labels with their parent label index and
  arrival edge id. Each node keeps a simple list of nondominated labels. A
  dominated label stays while a live label descends from it.
- **Dominance.** At the same node, label A dominates label B only if A's cost
  is at most B's, A uses at most as much of each resource, and
  visited(A) ⊆ visited(B). Visited sets are a machine word for up to 64 nodes
  and a flat slice of words beyond that.
- **Bounds.** A label whose resource use plus the minimum consumption to the
  sink exceeds a budget is dead. For signed costs the safe weak cost bound is
  the sum of all negative arc costs, each counted once. A reverse Bellman–Ford
  over at most n − |visited| arcs is a stronger candidate, kept only if
  measured to save labels. Never prune a prefix on its cost alone.
- **Status.** A solve that exhausts the search reports optimal or
  infeasible. A solve stopped by limits reports that it was interrupted, with
  the best complete path if any. The cheapest queued prefix is never reported
  as a lower bound.
- **Bidirectional join.** Forward and backward labels join at a vertex only if
  their visited sets intersect in exactly that vertex. The reference split is
  by arc count, with short paths covered explicitly; a halfway rule on one
  resource can miss paths that cross it with a zero increment or a large jump.
- **Buckets.** Resource-bucket screening (Sadykov, Uchoa and Pessoa) is a
  switchable layer over the bidirectional solver that only skips comparisons it
  can prove unnecessary; with it off the solver is the plain join.

## Testing

Focused coverage: compare completed solver costs and infeasibility
against independent exhaustive enumeration on small seeded graphs, and pass
returned paths through the checker. Include competing resource/cost prefixes,
competing visited sets where cost and resources alone would prune the only
elementary continuation, a negative last arc, negative costs, zero resource
increments, parallel arcs, infeasible budgets and interrupted search. Do not require
identical chosen paths when several optima exist. Reuse this coverage for the
stronger algorithms rather than mirroring their internals with new tests.

## Validation

For implementation tasks run `just check`, as required by repository guidance.
For records run `zdev check --format json` and `git diff --check`.
Benchmark timings remain outside ordinary CI; retain a concise report and
reproduction instructions, with raw results in ignored storage.

## Implementation references and benchmark comparison

[rezamirjaliliphd/ESPPRC](https://github.com/rezamirjaliliphd/ESPPRC) is an
implementation reference for bidirectional labeling, resource buckets,
elementary-state representation and SRI-aware pricing. Read it alongside its
upstream [cspy](https://github.com/torressa/cspy) and the papers it cites,
especially Sadykov, Uchoa and Pessoa's bucket-graph labeling algorithm. Use
these as sources of algorithmic ideas rather than copying the repository's
API and option set. Both projects use MIT licences; preserve applicable
notices if adapting code.

**Include the linked ESPPRC repository in the informational benchmarks.**
Pin the compared revision and use identical instances,
objective/resource semantics, cost signs, source and sink conventions and
elementary-path settings in the supported overlap, and run the same pricing
sequence through each solver. Record runtime, solution cost, completion status and available search
statistics, with compiler, hardware and thread settings. State whether timing
includes graph conversion; compare serial solvers first. Verify feasibility
independently and compare small-instance optima with exhaustive enumeration.

Use the repository's bundled pricing fixtures as initial comparison inputs,
then include a broader instance set. Its large stored reference outputs are
solver replay results, not independent optimality proofs, and its benchmark
suite does not establish broad competitiveness. Its current wrapper lacks
termination status and certified bounds, so omit time limits and early-stop
thresholds for completed-solve comparisons. Its documented validated setting
requires nonnegative resource increments and an increasing bounded critical
resource; arbitrary signed floor-cost coefficients and arbitrary resource
extensions have no established exactness guarantee there. See its
[validation](https://github.com/rezamirjaliliphd/ESPPRC/blob/main/docs/VALIDATION.md)
and [benchmark scope](https://github.com/rezamirjaliliphd/ESPPRC/blob/main/benchmarks/README.md).

## Literature context from cpkb

Consult these local KB sources when shaping the area and selecting algorithms:

- `wiki/topics/search/constrained-path-and-graph-search.md`: nondominated
  labels, continuation compatibility and lower bounds on remaining resources.
- `wiki/sources/2021-ahmadi-a-fast-exact-algorithm-for-the-resource-constrai.md`
  and `wiki/syntheses/constrained-path-search-line.md`: the Ahmadi–Tack–Harabor–Kilby
  bidirectional A* line, as an alternative foundation for constrained
  pathfinding. Check each algorithm's cost and resource assumptions.
- `wiki/sources/2026-kuroiwa-column-generation-with-domain-independent-dynami.md`:
  Kuroiwa and Lam's DIDP pricing work, for the boundary between a specialised
  path solver and generic pricing machinery.

The KB root is `/Users/zayenz/lab/knowledge/cpkb`. The initial assessment read
the maintained KB pages and ESPPRC source/documentation; it did not run or
benchmark ESPPRC or audit its correctness.
