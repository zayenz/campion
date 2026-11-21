# Scheduling basics

This brief records the plan agreed with the user on 2026-11-11. The roadmap is
in [roadmap.md](../_notes/roadmap-2026-11.md). It is the authoritative synthesis
for the area.

## Objective

Add the classical scheduling algorithms to Campion as tested, benchmarked
solvers.

Observable success:

- **Project scheduling.** From Rust, a caller gets:
  - earliest and latest starts, slack and a critical path;
  - temporal-network consistency with minimal distances or a negative-cycle
    witness;
  - RCPSP schedules from schedule-generation schemes with priority rules and
    forward-backward improvement, with LB0 and LB1 lower bounds.
- **Machine scheduling.** The classical single- and parallel-machine rules and
  exact algorithms solve their problems, and the fixed-interval problems are
  solved. Jackson's preemptive schedule and Carlier's algorithm are embeddable
  workspaces.
- **Shop scheduling.** Johnson's rule and NEH solve flow shops. A disjunctive
  graph evaluator, Giffler-Thompson, tabu search with the N5 neighbourhood and
  shifting bottleneck solve job shops.
- **Checking.** Every schedule passes an independent checker. Every exact
  result agrees with a brute-force oracle on small instances. Benchmark runs on
  PSPLIB, OR-Library and Taillard/JSPLIB instances agree with known optima or
  bounds.
- Each solver is a preview algorithm with a command, a manifest, a documentation
  page and Python and C++ bindings.

## Boundaries and non-goals

- **Three family crates, split by model shape** (user decision, 2026-11-11):

  | Crate | Model | Covers |
  |---|---|---|
  | `campion-project-scheduling` | Activities, durations, generalised precedences (minimum and maximum time lags), renewable resources | CPM, simple temporal networks, RCPSP and RCPSP/max |
  | `campion-machine-scheduling` | Jobs (p, r, d, w, prec, pmtn) on 1, P, Q or R machines, with an objective (Cmax, Lmax, ΣwC, ΣU, ΣwU, ΣwT, fmax); fixed intervals | Single and parallel machines, and the fixed-interval problems |
  | `campion-shop-scheduling` | Jobs as operation sequences on machines (F, J, O); a solution is a set of machine orders on the disjunctive graph | Flow, job and open shops. Depends on machine-scheduling, for Carlier inside shifting bottleneck |

  ADR 0001's one crate per problem class is read as one crate per model shape.
  One crate per α|β|γ class would be absurdly fine, and one scheduling crate
  would need the early general model the ADR rejects.
- **No α|β|γ dispatcher** and no reduction-graph engine. Each algorithm checks
  its own preconditions on the model and returns a typed error otherwise (for
  example, Smith's rule rejects release dates and precedences). Documentation
  and `algorithms.toml` record each algorithm's α|β|γ class.
- **The vallmo boundary** (architecture, "Relation to vallmo").
  - Campion owns pure functions over fixed task data (est, lct, p, demand,
    capacity) that are solvers, bounds, relaxations or checks in their own
    right. They come with caller-owned workspaces, no allocation per call,
    deterministic results, and witness sets that vallmo can turn into
    explanations. Examples are Jackson's preemptive schedule, overload and
    energy checks returning the violating set Ω, timetable profiles, energetic
    lower bounds and disjunctive-graph evaluation.
  - vallmo owns every rule that only narrows domains: edge-finding,
    not-first/not-last, detectable precedences, time-table edge finding,
    energetic adjustments, Θ-Λ filtering, lazy clause generation and CP-based
    exact search.
  - The theta-tree is added for vallmo's disjunctive propagator, which asked
    for it on 2026-11-21 (task `theta-tree`).
- **Excluded:**
  - PERT three-point statistics.
  - LP-based approximation (Lenstra-Shmoys-Tardos) and PTASs.
  - Exact CP scheduling.
- **Later, each on a trigger, not in the first tasks:**
  - the time-cost trade-off (after `campion-flow`);
  - energetic and LP bounds for RCPSP;
  - an RCPSP genetic algorithm;
  - iterated greedy for flow shop;
  - Tanaka's SSDP for 1‖ΣwjTj, with the OR-Library weighted-tardiness reader
    and the wt40, wt50 and wt100 manifests (no earlier solver reaches 40 jobs);
  - Hu and Coffman-Graham;
  - Gonzalez-Sahni;
  - job-shop branch and bound;
  - a bin-packing family with exact P‖Cmax.

## Terms and settled decisions

- **Time and costs.** Time and costs are `i64`. Objective sums are checked on
  entry for overflow, as in the graph brief.
- **Model semantics** (decided 2026-11-11).
  - A generalised precedence (i, j, l) means S_j ≥ S_i + l, with l of any
    sign. A maximum lag d from i to j is the precedence (j, i, −d). Start times
    are non-negative integers from origin 0. Latest starts are computed against
    the earliest project duration unless a deadline is given.
  - Schedule-generation schemes support classical RCPSP only: every
    precedence (i, j, l) has l ≥ p_i (l = p_i is a plain finish-start
    precedence), with renewable resources. Any smaller lag, and so any
    negative or maximum lag, is refused with a typed error. RCPSP/max files feed the temporal-network
    check.
  - `fmax` costs are weighted lateness w_j·(C_j − d_j) with w_j ≥ 0, or a
    non-decreasing step function given by integer (time, cost) breakpoints.
  - Uniform machines have integer speeds s_i ≥ 1, and job j takes
    ⌈p_j / s_i⌉ on machine i.
  - Search heuristics count work in `Limits::nodes` (one tabu iteration is one
    node), so a node budget gives repeatable runs.
- **Shared-crate rule.** A shared resource foundation crate appears only when
  two families need the same block. Until then:
  - timetable profiles live in project-scheduling (`cumulative` module);
  - Jackson's preemptive schedule and Carlier live in machine-scheduling
    (`unary` module).
- **Fixed-interval problems** (activity selection, weighted interval
  scheduling, interval partitioning) live in machine-scheduling (user decision,
  2026-11-11).
- **Recorded cost.** The objective value: makespan, Lmax, the weighted sum, or
  the number of late jobs. For CPM it is the project duration. For a temporal
  network it is the sum of earliest start times, or `Infeasible` with the
  witness in the library result.
- **Solver ids.** `project.<algorithm>`, `machine.<algorithm>` and
  `shop.<algorithm>`, for example `project.serial_sgs`, `machine.moore_hodgson`
  and `shop.neh`.
- **Command line.** `campion project …`, `campion machine …` and
  `campion shop …`, following the graph area's command conventions.
- **Brute-force oracles.**
  - Project: enumerate precedence-feasible activity lists through the serial
    SGS. It reaches an optimal active schedule for regular objectives (Kolisch
    1996, citation *Unverified*).
  - Machine: enumerate permutations, and machine assignments for parallel
    machines.
  - Shop: enumerate machine orders.
- **Formats** (Iris specs in each crate's `formats/`):
  - PSPLIB `.sm` and RCPSP/max;
  - OR-Library weighted tardiness (`wt40`, `wt50`, `wt100`);
  - the job-shop layout Iris already reads (`~/gecode/iris/formats/jobshop`);
  - Taillard's original layout (a times matrix then a machines matrix,
    1-based);
  - a simple native format for each model, with a hand-written writer.
- **Fetch-only sources,** never committed: PSPLIB and OR-Library (licence not
  found), JSPLIB (no licence) and BPPLIB (CC BY-NC-ND).
  - Taillard's flow-shop and job-shop instances are reproduced by a seeded
    generator from the published seeds. This is checked against the published
    files.
  - Manifests allow unknown optima and record best bounds where they are open.
- **Conventions.** The graph brief's "Settled decisions" apply where they
  concern a family: maturity straight to preview, one manifest per solver, the
  command line, ties, limits and licences. Heuristics report `Feasible`, and
  manifests for them record `best_bound`.
- **Publishing.** Each crate stays `publish = false` until its first algorithm
  reaches preview.

## Open questions

None at creation.

## Testing

Broader regression coverage, as in the graph brief:

- every schedule through an independent checker, which is itself tested against
  deliberately wrong schedules;
- exact algorithms against the brute-force oracle on small generated instances;
- heuristics checked for feasibility, and for their guaranteed bounds where one
  exists (Graham's 2−1/m, LPT's 4/3−1/(3m));
- property tests over permuted job order where the optimum is order-independent;
- counting-allocator tests for embeddable workspaces (JPS, Carlier, timetable
  profile, disjunctive-graph evaluator).

## Validation

Run `just rust` for changes confined to Rust, and `just check` for changes that
reach the bindings. For records, run `git diff --check` and
`zdev check --format json`.

## Sources

- Brucker, *Scheduling Algorithms*, and Pinedo, *Scheduling*: the classical
  results (Smith, Jackson, Moore-Hodgson, Lawler, McNaughton, Graham, Johnson).
- Kolisch and Hartmann, schedule-generation schemes and priority rules;
  cpkb `2000-hartmann-experimental-evaluation-of-state-of-the-art-heur`.
- Valls, Ballestín and Quintanilla, EJOR 165 (2005): forward-backward
  improvement.
- Carlier 1982; Horn 1974 (Jackson's preemptive schedule).
- Nawaz, Enscore and Ham 1983, with Taillard's 1990 acceleration.
- Nowicki and Smutnicki, Management Science 42(6), 1996: TSAB with N5.
- Adams, Balas and Zawack 1988: shifting bottleneck (*Unverified* details).
- cpkb on the vallmo boundary: `2025-hebrard-disjunctive-scheduling-in-tempo`,
  `2014-derrien-a-new-characterization-of-relevant-intervals-for`,
  `2015-gay-simple-and-scalable-time-table-filtering-for-the` and
  `2013-schutt-solving-rcpsp-max-by-lazy-clause-generation`.
- Benchmarks:
  - PSPLIB, https://www.om-db.wi.tum.de/psplib/
  - OR-Library weighted tardiness,
    https://people.brunel.ac.uk/~mastjjb/jeb/orlib/wtinfo.html
  - JSPLIB, https://github.com/tamy0612/JSPLIB (bounds are stale)
  - current Taillard and DMU bounds, https://optimizizer.com/TA.php
