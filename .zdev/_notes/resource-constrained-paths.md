# Resource-constrained paths

Agreed direction, 2026-11-13, now recorded in the
[resource-constrained-path area](../resource-constrained-path/brief.md).
That brief and its tasks are authoritative; this note retains the initial
assessment and references.

## Purpose and initial scope

Find a minimum-cost source-to-sink path subject to resource budgets and, for
the elementary problem (ESPPRC), no repeated vertices. This is useful both as
a standalone solver and as a pricing subproblem in column generation for
routing and scheduling. Campion owns the path solver; a master problem,
branch-and-price framework and CP domain filtering are outside this scope.

Start with additive nonnegative resource consumptions, upper budgets, signed
objective costs and elementary paths. Use straightforward exact forward
labeling with sound dominance as the baseline, an independent solution
checker and exhaustive enumeration on small instances. Return explicit solve
status, including when a limit interrupts search. Support repeated solves
with changed objective costs for pricing consumers.

Follow the simple solver with smarter algorithms, including bidirectional
labeling and resource buckets. Defer time windows, relaxed elementarity, arbitrary resource
extension callbacks and subset-row inequality (SRI) pricing costs until a
consumer needs them. Do not transfer nonnegative-cost A* guarantees to signed
pricing costs without establishing the required assumptions.

## Task outline

When creating the area, split the work around these outcomes:

1. **Simple exact solution.** Add the family model, checker, small-instance
   oracle and straightforward forward-labeling solver for the initial scope.
2. **Smarter algorithms.** Add bidirectional labeling and resource-bucket
   techniques, drawing on the references below. Check their results against
   the simple solver and oracle under the same model assumptions.
3. **Informational benchmarking.** Compare the Campion algorithms with one
   another and with the linked ESPPRC repository. Record what the measurements
   say about useful algorithm choices and remaining weaknesses.

Building the solvers is the main work. Benchmarking is a supporting task
afterwards, with no speed target or promotion gate.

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
objective/resource semantics and elementary-path settings in the supported
overlap. Record runtime, solution cost, completion status and available search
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
