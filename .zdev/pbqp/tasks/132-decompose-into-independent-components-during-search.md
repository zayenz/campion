+++
schema_version = 1
id = "pbqp-132"
key = "dds"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "search"
blocked_by = ["pbqp-131", "pbqp-088"]
+++
# Decompose into independent components during search

## Outcome

Depth-first branch and bound splits a search node whose propagated live graph has two or more components with an undecided node into an AND node, solves the components fail-first under per-component budgets with pbqp-131's AND-node step, and composes their results, as the experimental algorithm `pbqp.dfs_bab_wdeg_edac_dds`, measured against the default on the pairwise, compiler and generated layout tracks.

## Context

The user decided on 2026-11-23 to build decomposition during search (Mann, Tack and Will 2007) now, with pbqp-131's root split as its depth-0 case. [decomposition-during-search.md](../background/decomposition-during-search.md) holds the design lessons (§3) and the interactions to settle (§4); pbqp-088 adds the measured check policy and ordering to that note, and this task follows them. The motivating case is the second Loom report's 12,024-node component (note §1), where the default stops at 60 s with a 45% gap; whether fragmentation causes it is pbqp-088's hypothesis, and the paper itself reports much smaller gains for branch and bound than for counting (note §2), so the benchmark decides.

Restricting node selection to one component, as Gecode's decomposing brancher does, is the starting mechanism, but Campion's propagation is not component-local (note §3.5: unary projection's `prune_reaching`, `SearchState::propagate`'s whole-state cutoff). The AND step's contract from pbqp-131 defines the budget's mapping to c₀ and the cutoff, the four component outcomes (infeasible, optimal, cutoff, interrupted; note §3.4), completion, restoration between siblings and how bounds in one component affect the others; this task applies it at search nodes, including nested splits. The global incumbent is offered only when every component has a witness extending the current path. Measurement plan (decided 2026-12-12 after the external review): this is the separately requested experiment, with its own result after pbqp-131. pbqp-088 measured splits at 63% of default search nodes on the open compiler cases, under 1% on the pairwise track, and a from-scratch component scan at about 10% of compiler propagation time. Start with its recommended scan at each stable node and the default order. Then count the substantial splits that remain after RII (`pbqp.dfs_bab_wdeg_edac_rii`) and compare with LAP (`pbqp.dfs_bab_wdeg_edac_lap`) as a separate competitor, without assuming the features compose. Consider scanning less often only on evidence from that second comparison. [decomposition-during-search.md](../background/decomposition-during-search.md) §3, item 2, explains why the forward change feed cannot maintain components across undo by itself; reject a persistent component cache until the scan pays. Start from search/dfs.rs's `Dfs`, its node selection and `finish`, search/ordering.rs, exact::solve and pbqp-131's AND-node step. Read the [search slice](../slices/search.md).

## Boundaries

- No caching of component results under boundary assignments; that is a follow-up if the measurement shows recurring components.
- HBFS, the parallel portfolio, proof mode and solves with a discrepancy limit keep the unsplit search. Proof composition is later work.
- Register `pbqp.dfs_bab_wdeg_edac_dds` at experimental in algorithms.toml when it becomes runnable (AGENTS.md, D14), and expose it wherever the registry test requires registered ids, as pbqp-082 did for `pbqp.dfs_bab_wdeg_vac`. Promotion goes through s5b-study.
- Configurations without the split keep their behaviour and node counts.

## Done when

- [x] The module docs state when a node splits (the check policy from pbqp-088), the component order, the budget rule and its tightening, the four component outcomes and how they compose into the node's result, how wdeg weights and last conflict behave across components, and how assumptions, warm starts and the incumbent's value ordering restrict to components.
- [x] A property test on small generated instances, with ∞ entries and negative costs, shows the optimum, status and interrupted lower bounds agree with brute force and the assignment passes the checker, on i64 and on dyadic f64 if f64 keeps the split; otherwise f64 keeps the unsplit search and the docs give D2's reason. The generator includes instances that stay connected after root propagation and split below the root into two still-undecided cyclic cores joined through a hub, and the test checks that non-root AND nodes occur.
- [x] Focused tests cover an AND node closed by an infeasible component, one closed by a cutoff under a feasible incumbent without an infeasible result, a nested split and restoration into a sibling branch, a limit stop inside a component with and without every component witnessed, a component finishing without stopping the solve, the unsplit fallback for HBFS, the portfolio, proof mode and a discrepancy limit, and identical node counts and results over two runs (D18).
- [x] Solve statistics report AND nodes and the components they created, and their docs state what the counts mean.
- [x] Manifests run the algorithm on the gap, compiler and generated layout (pbqp-123, runnable i64 entries) manifests; the task result reports proved count, PAR2 and nodes against `pbqp.dfs_bab_wdeg_edac`, and separately against `pbqp.dfs_bab_wdeg_edac_rii` and `pbqp.dfs_bab_wdeg_edac_lap`, by the brief's ranking rule, together with the number of substantial splits that remain under RII, measured from a clean snapshot on the M1 Max one run at a time, and decomposition-during-search.md gains the results.

## Validation

- Run `just check`.
- Run the benchmark manifests from a clean checkout, one run at a time, recording the one-minute load before and after.

## Result

Depth-first branch and bound can split a stable search node into an AND node and solve its components under per-component budgets, as pbqp.dfs_bab_wdeg_edac_dds at experimental. It proves 38 of 43 entries, the same as the default, with PAR2 0.6% lower (a tie under the ranking rule), 5 to 8% fewer nodes on three entries and a median CPU ratio of 1.000; the default is unchanged.

Validation:

- just check: exit 0 (Rust, Python 929 passed, C++ 19/19 ctests)
- Independent brute-force comparison: 20,000 instances, 140,000 runs and about 522,000 node-limited runs without a failure
- Node counts of configurations without the split are identical before and after on the gate manifests
- Benchmark manifests run twice from a clean snapshot, one run at a time; evidence in campion-evidence/campion/pbqp-132
