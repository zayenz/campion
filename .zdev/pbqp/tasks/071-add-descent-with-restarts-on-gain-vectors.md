+++
schema_version = 1
id = "pbqp-071"
key = "descent"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-069"]
+++
# Add descent with restarts on gain vectors

## Outcome

A local-search solver improves an initial solution by ICM/min-conflicts descent with seeded restarts on incrementally maintained gain vectors, as benchmark configuration `pbqp.ls_descent`.

## Context

D10 in `brief.md` and [primal-and-proofs.md](../background/primal-and-proofs.md) Q4 settle the design: per node and option, a gain pair of (∞ count, finite sum) updated in O(degree·d) per move, moves compared lexicographically with violations first rather than with a big-M penalty, descent with restarts, seeded and iteration-budgeted in deterministic use. D19 provides adjacency iteration as (neighbour, edge, orientation) and O(1) oriented matrix entries (`crates/campion-pbqp/src/working.rs`, `model.rs`). The RN heuristic in `heuristic.rs` gives the start; follow its configuration and runner wiring (pbqp-020) for a benchmark-only id, with a time or iteration limit. Read the [primal slice](../slices/primal.md).

## Boundaries

- Seeded per run; the same seed and iteration budget give the same result (D18).
- No registration; costs are reported by the checker, never from the gain sums.

## Done when

- [x] `pbqp.ls_descent` runs from the RN solution, and its documentation states the move rule, restart rule and budget.
- [x] A property test shows the gain vectors equal a recomputation from scratch after random move sequences, including ∞ entries.
- [x] Every reported solution passes the checker, repeated runs with one seed give identical results, and manifests run it on the gap, mid-sized and compiler manifests with the task result reporting primal integral and time to best-known against `pbqp.rn_llvm`.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Adds campion_pbqp::local_search (benchmark id pbqp.ls_descent, experimental): ICM/min-conflicts descent from RN_LLVM's assignment on incrementally maintained gain pairs (∞ count, exact finite sum), compared violations first, with seeded restarts that perturb a breadth-first ball around the best assignment. Moves are budgeted by Limits.nodes and time; every reported cost comes from the checker, including RN-optimal results; the incumbent breaks ties by (cost, lexicographic assignment) per D18. Wired through a runner adapter, a campion-bench arm with a seed, the registry and three manifests. Against pbqp.rn_llvm (seed 0, 60 s, M1 Max, wall time only), mean primal integral and mean time to best-known: gap 20.09 / 90.0 s -> 0.105 / 15.0 s (best-known reached 2/8 -> 7/8); mid 12.83 / 120 s -> 0.0087 / 0.32 s (0/15 -> 15/15); compiler 0.181 / 4.10 s -> 0.144 / 0.45 s (29/30 -> 30/30, optimal 4 -> 10). Never worse than RN on any of 54 entries. The compiler ls_descent segment is measured under load (one-minute load 8.47 -> 39.83). It found sqlite3GenerateConstraintChecks at 1009.197880, below the manifest best_bound 1060.46903; cap131 stays above its optimum (8037454 vs 7934385).

Validation:

- just rust passed (fmt, clippy -D warnings, workspace tests, docs); cargo test -p campion-pbqp --all-features local_search: 9 passed; gain-vector proptest against from-scratch recomputation with ∞ entries; brute-force proptests on i64 and dyadic f64; seed and move-limit determinism, also at benchmark level with node_limit 200000 run twice; figures reproduced by figures.py from stored JSONL; independent verifier PASS after corrections (checker recomputation on the RN-optimal path, D18 incumbent tie-break for i64 and drifted f64 sums); zdev check ok; git diff --check clean.
