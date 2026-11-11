+++
schema_version = 1
id = "pbqp-073"
key = "discrepancy-limit"
area = "pbqp"
status = "open"
complexity = "standard"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-053", "pbqp-068"]
+++
# Add a discrepancy limit to exact solves

## Outcome

Exact solve inputs take a discrepancy limit that bounds how often DFS departs from its value order, so LNS can call the same solve, and proof mode logs only the subtrees it closed.

## Context

D7 in `brief.md` adds a discrepancy limit from S4 as a PBQP solve option, not a change to `campion_core::Limits`, so LNS can call the same solve; UDGVNS rebuilds neighbourhoods by LDS with a growing discrepancy limit ([primal-and-proofs.md](../background/primal-and-proofs.md) Q4). Inputs are `exact::Inputs` in `crates/campion-pbqp/src/exact.rs`; DFS is in `search/dfs.rs`. A search cut by the limit is incomplete, so it must not claim optimality or infeasibility, and its proof concludes only the bounds it has (D9).

## Boundaries

- Without a discrepancy limit, every configuration keeps its behaviour and node counts.

## Done when

- [ ] `exact::Inputs` takes an optional discrepancy limit, documented with what counts as a discrepancy under d-way and binary branching.
- [ ] Tests show a limit of zero follows the value order only, a limit stops the search with `Feasible` or `Unknown` rather than `Optimal` or `Infeasible`, and a large enough limit gives the unlimited result.
- [ ] Proof-mode solves with a discrepancy limit write proofs that VeriPB accepts on brute-forceable fixtures.

## Validation

- Run `just check`.
