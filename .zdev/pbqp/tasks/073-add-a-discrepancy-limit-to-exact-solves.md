+++
schema_version = 1
id = "pbqp-073"
key = "discrepancy-limit"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-053"]
+++
# Add a discrepancy limit to exact solves

## Outcome

Exact solve inputs take a discrepancy limit that bounds how often DFS departs from its value order, so LNS can call the same solve, and proof mode logs only the subtrees it closed.

## Context

D7 in `brief.md` adds a discrepancy limit from S4 as a PBQP solve option, not a change to `campion_core::Limits`, so LNS can call the same solve; UDGVNS rebuilds neighbourhoods by LDS with a growing discrepancy limit ([primal-and-proofs.md](../background/primal-and-proofs.md) Q4). Inputs are `exact::Inputs` in `crates/campion-pbqp/src/exact.rs`; DFS is in `search/dfs.rs`. A search cut by the limit is incomplete, so it must not claim optimality or infeasibility, and its proof concludes only the bounds it has (D9).

## Boundaries

- Without a discrepancy limit, every configuration keeps its behaviour and node counts.

## Done when

- [x] `exact::Inputs` takes an optional discrepancy limit, documented with what counts as a discrepancy under d-way and binary branching.
- [x] Tests show a limit of zero follows the value order only, a limit stops the search with `Feasible` or `Unknown` rather than `Optimal` or `Infeasible`, and a large enough limit gives the unlimited result.
- [x] Proof-mode solves with a discrepancy limit write proofs that VeriPB accepts on brute-forceable fixtures.

## Validation

- Run `just check`.

## Result

exact::Inputs takes an optional discrepancy limit for DFS and Luby solves: the k-th option in value order costs k under d-way and binary branching alike; a branch over the limit is cut and its bound joins the lower bound, so a cut solve reports Feasible or Unknown. HBFS, parallel HBFS and deterministic HBFS refuse a limit with SolveError::UnsupportedDiscrepancyLimit, and portfolios check every selected worker. In proof mode a Cut event marks the frame and its ancestors incomplete, and the proof concludes the root's bound. The bindings do not expose the option. Without a limit, 48 node-limited gap runs are identical.

Validation:

- just check passed; just veripb passed, including the new discrepancy-limit tier-2 test; 48 gap runs identical before and after without a limit; zdev check pbqp ok
