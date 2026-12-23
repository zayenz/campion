+++
schema_version = 1
id = "scheduling-039"
key = "tabu-search"
area = "scheduling"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
blocked_by = ["scheduling-038", "scheduling-032"]
+++
# Add Nowicki-Smutnicki tabu search with the N5 neighbourhood

## Outcome

Tabu search with the N5 neighbourhood improves job-shop schedules on the disjunctive-graph evaluator, as `shop.tabu_search`, with a command, a manifest and a page.

## Context

Read Nowicki and Smutnicki, Management Science 42(6), 1996 (TSAB). Implement the tabu-search core of TSAB with N5: a tabu list of fixed tenure, and aspiration when a tabu move gives a makespan below the best found. Leave out TSAB's back-jump list; record it as later work on its page. Start from a Giffler-Thompson schedule rather than the paper's INSA. Moves come from the evaluator's critical blocks. The evaluator from `disjunctive-graph` (`scheduling-032`) recomputes the whole graph after a swap. Measure the share of time that recomputation takes on the generated and Taillard job shops; if it dominates, add an update of only the dirty forward and backward cones of the swapped pair behind the same swap entry point, tested to equal the whole recomputation after every accepted swap, and keep the old path as the reference. One iteration is one node: it counts against `Limits::nodes` and in the run's statistics. The search also honours the time limit, is deterministic under a fixed node budget with no time limit (`Limits.time = None`), and reports `Feasible` with the Giffler-Thompson lower bound, or `Optimal` when the makespan meets it.

## Done when

- [x] Results pass the checker, are no longer than the start, and on small generated job shops are never shorter than the oracle's optimum.
- [x] On a hand-worked fixture, the N5 moves are exactly the swaps that the paper's neighbourhood allows.
- [x] A traceable fixture shows a move refused as tabu and, later, a tabu move taken by aspiration because it beats the best makespan.
- [x] Two runs with the same node budget and no time limit give the same schedule and the same node count, which the statistics report.
- [x] A separate test shows that a time limit ends the search.
- [x] The page states the measured share of time in graph evaluation, and if a dirty-cone update was added, a test shows it equals the whole recomputation after random accepted swaps and a rejected cyclic swap leaves the previous result intact.
- [x] It runs from `campion shop`, `benchmarks/shop-tabu-search.toml` holds generated instances and runs through `campion-bench`, and it has a page.

## Validation

- Run `just rust`.
- Run `just bench` on `benchmarks/shop-tabu-search.toml`; a dirty-checkout warning is expected here, and the recorded run belongs to scheduling-057.

## Result

shop.tabu_search runs from the crate, runner, CLI and manifest, with a page that records why the dirty-cone update was left out.

Validation:

- cargo clippy, cargo doc and the shop, facade, CLI and bench tests passed after the rebase
- Independent verifier: PASS after one page correction; about 200,000 comparisons with a separate implementation agreed
