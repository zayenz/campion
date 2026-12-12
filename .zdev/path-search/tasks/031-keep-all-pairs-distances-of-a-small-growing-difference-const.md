+++
schema_version = 1
id = "path-search-031"
key = "dense-difference-constraints"
area = "path-search"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = []
+++
# Keep all-pairs distances of a small growing difference-constraint system

## Outcome

`campion-path-search` has a dense incremental difference-constraint workspace for systems of up to a few hundred nodes. It keeps the shortest distance between every pair of nodes as constraints x_to − x_from ≤ w are added, with LIFO mark and rollback. An addition reports the node pairs whose distance fell, or a rejection with a negative-cycle path. `distance(u, v)` is a constant-time lookup. A path query returns a walk of constraints older than a given mark whose total weight is at most a bound, as `DifferenceConstraints::bounded_path` does.

## Context

vallmo's SMT solver (Argemone) runs its difference-logic theory on `DifferenceConstraints` (`crates/campion-path-search/src/difference_constraints.rs`; path-search-021, 023, 024). With theory propagation on, after each accepted constraint it searches for the watched atoms x − y ≤ c that the system now implies: a bounded backward and forward Dijkstra on reduced weights over `outgoing`/`incoming`, then a scan of the atom constraints at the reached nodes. A propagated atom is explained lazily with `bounded_path` at the mark recorded when it was propagated.

On small dense instances this search dominates the solve. On the QF_IDL benchmarks bcnscheduling100 and bcnscheduling105 (20 Int nodes, 120 Bools), after vallmo cut the scan (vallmo commit ec971f8; `docs/benchmarks/README.md` section "Implied atom scan" in vallmo), the implied-atom search still takes 71–76% of solve CPU, 57% of it in the backward search. Each call is cheap (about 5–6 nodes settled, 37–40 constraints relaxed), but there are 85–102 calls per conflict. Argemone reaches about 3,300–3,600 conflicts per CPU second; z3 runs about 13,600, and bcnscheduling105 needs z3's 68,186 conflicts within 10 s. So the per-call cost has to fall about 3×; vallmo's own changes gave about 1.5×. Across the diagnosed dense group, Argemone's per-conflict cost with propagation on is 4–5× z3's.

z3 uses a dense incremental all-pairs matrix (its dense difference-logic theory) on eight of the twelve benchmarks in that diagnosis, and yices2 picks Floyd–Warshall for difference logic up to 200 variables. With a matrix, the host answers "is x − y ≤ c implied" by one lookup of d(y, x), and after an addition it only needs to look at atoms on the pairs whose distance fell.

Known technique for an addition u → v with weight w: it is infeasible iff d(v, u) + w < 0, and the negative cycle is the new constraint plus a shortest v → u walk. Otherwise d(i, j) improves only to d(i, u) + w + d(v, j). Restricting i to the nodes whose distance to v improves through u, and j to the nodes whose distance from u improves through v, makes the update proportional to the cells that actually change. Rollback can restore changed cells from a trail.

The hardest requirement, from vallmo's external design review: an explanation must be valid as of the recorded mark, not the current matrix. After later additions d(u, v) can be shorter than at the mark, and walks reconstructed from the current matrix can use newer constraints. So `path(u, v, bound, mark)` must return only constraints older than the mark. Recording a witness per changed cell, keyed so it survives rollback, is one option. Running the existing reduced-cost Dijkstra over the older constraints is another; explanation queries are far rarer than implied-atom checks. Choose by measurement.

## Boundaries

- Additions only: `DifferenceConstraints` keeps its public API and documented behaviour. Sharing private scratch or the range rule with it is fine.
- No propagation rule and no atom bookkeeping: which atoms are watched, implied or propagated stays the host's. The workspace answers distances, changed pairs and witness paths.
- Weights stay `i64` under a documented range rule, in the style of the module's existing one, so that no sum overflows; wide weights are a separate request. No general deletion, no UTVPI constraints and no growing node count or weight limit, as the brief's difference-constraints section decides.
- Keep project scheduling's batch `stn` separate.
- No change in vallmo; vallmo adopts the workspace in its own task after this lands.

## Done when

- [x] A documented type in `campion-path-search` provides: construction with a node count and weight limit, with a stated maximum node count or memory bound; `add` returning acceptance with the pairs whose distance fell, or a rejection with a negative-cycle path of constraint ids, a refusal leaving the workspace unchanged; `distance(u, v)` in constant time, with no path distinguishable from a finite distance; `mark` and LIFO `rollback` that restore every distance exactly; and a path query taking a source, target, bound and mark, returning constraint ids older than the mark forming a walk within the bound, or none.
- [x] A differential property test runs random additions and rollbacks on generated systems. It checks every distance against Floyd–Warshall or Bellman–Ford over the present constraints, and the changed pairs against the before and after matrices. Every rejection must be a real negative cycle closing with the added constraint, and every acceptance feasible. Path answers at a random valid mark are compared with Bellman–Ford over the constraints older than that mark, and each returned walk is checked.
- [x] A rolled-back mark is handled as the documentation states, consistent with `DifferenceConstraints`.
- [x] Once warm, additions, rollbacks and queries within the capacity already reached allocate nothing, shown in a counting-allocator test like `tests/difference_constraints_allocation.rs`.
- [x] A benchmark under `crates/campion-path-search/benches/` compares the new workspace with `DifferenceConstraints` on generated dense systems of about 20, 50, 100 and 200 nodes. It times additions with rollbacks, and the work to find all newly implied pairs within a bound after each addition: changed pairs for the new workspace, the bounded forward and backward Dijkstra a host would run for the old one. It also times the path query. The task result reports the numbers and the node count above which the dense workspace stops paying.

## Validation

- Run `just rust`.
- Run the new benchmark once and record its numbers in the task result.
- Run `git diff --check` and `zdev check --format json`.

## Result

DenseDifferenceConstraints maintains all-pairs distances for up to 512 nodes. Each strict decrease records its previous version, prefix, new edge and suffix. The same history supports rollback and lets bounded_path recover a witness whose newest edge predates the mark. The existing sparse workspace is unchanged.

Validation:

- just rust passed, including differential checks against Floyd–Warshall and Bellman–Ford and zero allocations on warm replay. The independent review also passed the Python and C++ checks.
- Compared mark-filtered Dijkstra with stored versions before choosing. At 20/50/100/200 nodes with one explanation per 100 accepted additions, median µs per 400-attempt trace were 109.2/702.1/1498/3459 for Dijkstra and 37.41/336.8/905/2831 for versions. Versions also won at zero and one explanation per acceptance, including conflict paths. The 200-node prototypes retained 5.8 MB and 29.2 MB respectively. One-minute load ranged from 11.47 to 47.22 across the comparison runs.
- Ran the optimized difference_constraints benchmark separately on an Apple M1 Max, 200 samples × 2 iterations. One-minute load fell from 23.55 to 13.31. Each trace starts about 25% dense and attempts 400 additions (300 accepted, 100 conflicts) before rollback. Both hosts found the same new implications at bound −3. The separate path batch contains 400 historical queries.
- Median µs per batch, dense/sparse, in order of 20, 50, 100, 200, 300, 400 and 512 nodes. Updates and rollback alone took 29.31/24.64, 312.2/116, 877.5/223.3, 2823/171.1, 6129/599, 8147/1294 and 12620/2108.
- Updates and rollback including implication discovery took 29.39/420.1, 318.3/3020, 884.6/2515, 2836/3858, 6228/7042, 8240/12880 and 12720/11540 µs. Historical paths took 4.728/368.6, 8.291/1131, 7.583/3116, 7.697/8781, 10.58/18730, 9.166/31070 and 10.47/58870 µs.
- Dense won with implication discovery through 400 nodes and lost at 512 on these fixtures. Sample ranges overlapped at 512. An independent run reproduced the crossover (8136/12940 µs at 400 and 12400/11470 at 512, one-minute load 72.69 to 22.00). The cutoff depends on workload.
- git diff --check and zdev check --format json passed.
- Independent verifier passed (Codex gpt-6.1-sol, snapshot Wc98337d9759fcea3).
