+++
schema_version = 1
id = "pbqp-053"
key = "proof-search"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = ["pbqp-052", "clique-004"]
+++
# Log DFS branch-and-bound proofs

## Outcome

Sequential DFS in proof mode logs its decisions, per-node bounds, UB prunes, propagation removals and closed subtrees, so a finished solve's proof concludes optimality or infeasibility, and VeriPB accepts the proofs of `pbqp.dfs_bab` and `pbqp.dfs_bab_wdeg_edac` on the benchmark subset.

## Context

This is the rest of the first S6 step (D14, D19 in `brief.md`). [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 gives the steps: a `pol` with the cumulative Δ when a bound is used, `rup` of the negated path when c₀ reaches UB, `pol` then `rup` for a bound removal, and Gocht's RUP clause per closed subtree, so the right branch gets ¬x by unit propagation and the parent closes by RUP. Its Keeping it small paragraph proposes `obju diff` after the root and logging only the Δ changed since, which `SearchState::moves_since` and the move journal provide (D19, Listable Δ changes; `crates/campion-pbqp/src/search.rs`). DFS lives in `search/dfs.rs` and search events in `search/events.rs`. R0, RE and RI always run during search and are EPTs. Ordering, including dom/wdeg and last-conflict, needs no proof. A solve stopped by a limit keeps a bounds conclusion. Read the [proofs slice](../slices/proofs.md). The family-free `rup`, `pol` and `red` writers come from clique-004 in `campion-proof` (`.zdev/clique/brief.md`, "Proofs"); use and extend that API rather than writing PBQP-specific ones.

## Boundaries

- Sequential DFS only, with d-way and binary branching; RII and RM stay refused.
- A stopped solve concludes no stronger bound than the solver reports.

## Done when

- [x] A finished proof-mode solve concludes optimality of the incumbent, or infeasibility, and a stopped one concludes bounds.
- [x] Tier-1 tests write proofs for both branching modes on brute-forceable generated instances, including infeasible ones and ones with assumptions, and a tier-2 check runs VeriPB with every proof accepted.
- [x] VeriPB accepts the proofs of `pbqp.dfs_bab` and `pbqp.dfs_bab_wdeg_edac` on every instance of the proof manifest that finishes within its limit.
- [x] The task result reports, per instance, solve time with and without proof mode, proof size and VeriPB check time.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

DFS proof mode logs decisions, per-node bounds, bound removals, failures, leaves and closed subtrees, so a finished solve's VeriPB proof concludes optimality or infeasibility and a stopped one concludes its bounds. New Prune and Leaf search events cost nothing with proofs off (identical node counts on 56 runs). VeriPB accepts every proof of the proof manifest; CELAR6-SUB0 dfs-bab is accepted only after 5,499 s, so removal-by-bound RUPs need a cheaper derivation.

Validation:

- just check passed; just veripb passed (200 generated instances); just proof-check: 17 accepted within 600 s, CELAR6-SUB0 dfs-bab accepted by a separate full VeriPB run (159:159, 5,499 s); independent Codex verification found no soundness defect and rejected a mutated RUP; ruff format/check and ty pass on proof_check.py
