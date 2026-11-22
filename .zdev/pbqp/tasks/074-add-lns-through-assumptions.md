+++
schema_version = 1
id = "pbqp-074"
key = "lns"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "primal"
blocked_by = ["pbqp-070", "pbqp-073", "pbqp-071"]
+++
# Add LNS through assumptions

## Outcome

A UDGVNS-style LNS repeatedly frees a tree-decomposition cluster or BFS ball of adaptive size, fixes the rest to the incumbent through assumptions, and repairs it with the exact solve under node and discrepancy limits, as benchmark configuration `pbqp.lns`. It is a solution-only method: it reports `Feasible` with its best solution, or `Unknown`, never `Optimal` or `Infeasible`.

## Context

D10 in `brief.md` gives the basic plan, and [primal-and-proofs.md](../background/primal-and-proofs.md) Q4 describes UDGVNS (Ouali et al. 2020; toulbar2 `-vns`, k_min 4, Add1/Jump growth, Mult2 discrepancy growth, complete at maximal k and discrepancy). Neighbourhoods come from the elim-order task's decomposition of the interaction graph; a neighbourhood that forms a forest or has treewidth ≤ 2 can go to the exact solve with RII, which then solves it exactly. The sub-solve uses D7 assumptions, a warm start from the incumbent and the discrepancy-limit task's input. Extracting a separate sub-instance is built only if assumption setup dominates (D10, D15), so measure its share. UDGVNS is complete once k and the discrepancy limit are maximal, but its repair searches are not proof-logged (primal slice), so a proof could not justify a claim of optimality or infeasibility from them; LNS therefore never makes one, and a user who wants a proof runs an exact configuration, which primal-workers can seed with LNS. Read the [primal slice](../slices/primal.md).

## Boundaries

- Seeded per run with work counted in nodes, so runs are deterministic under a node budget (D18).
- Status is `Feasible` or `Unknown` only, even when the maximal neighbourhood is exhausted.
- LNS sub-solves are never proof-logged; in proof mode `pbqp.lns` logs each solution with `soli` and concludes only the bounds it has logged.

## Done when

- [x] `pbqp.lns` runs from the RN or descent solution, and its documentation states the neighbourhoods, the growth of k and of the discrepancy limit, and the solution-only result contract.
- [x] Every reported solution passes the checker, and repeated seeded runs under a node budget give identical results.
- [x] A focused test on a small instance where the neighbourhood grows to the whole graph and the repair search exhausts it shows the status stays `Feasible`, and that in proof mode the proof concludes bounds, not optimality, and VeriPB accepts it; an infeasible instance gives `Unknown`.
- [x] Manifests run it on the gap, mid-sized and compiler manifests, and the task result reports primal integral and time to best-known against `pbqp.ls_tabu` and `pbqp.dfs_bab_wdeg_edac`, and the share of time spent setting up assumptions.

## Validation

- Run `just check`.
- Run `just bench` on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Added pbqp.lns, UDGVNS-style LNS through D7 assumptions with toulbar2's k and discrepancy-limit growth, solution-only results and a proof mode that logs solutions and concludes bounds. Measured under load it beats pbqp.ls_tabu on every track and is close to pbqp.dfs_bab_wdeg_edac, improving only sqlite3GenerateConstraintChecks; setup share pooled 0.24/0.02/0.37.

Validation:

- just check and just veripb passed; LNS tests (8), local_search tests, clippy with and without features, registry test pass; checker accepted 175 final solutions; node-limited reruns identical; codex re-verifier PASS after a D18 tie fix; zdev check ok; git diff --check clean.
