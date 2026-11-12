+++
schema_version = 1
id = "pbqp-055"
key = "proof-rii"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "proofs"
blocked_by = ["pbqp-053", "pbqp-051", "clique-004", "pbqp-105"]
+++
# Log red proofs for RII

## Outcome

Proof mode accepts RII, logging each elimination with `red`-introduced auxiliary literals as certified DP does, and VeriPB accepts the proofs of `pbqp.dfs_bab_rii` and `pbqp.dfs_bab_wdeg_edac_rii` on the benchmark subset.

## Context

The second S6 step (D14, D19 in `brief.md`). [primal-and-proofs.md](../background/primal-and-proofs.md) Q2 (Variable elimination) gives the concrete RII form: pair literals z for (j, k), reusing the original edge's y literals when one exists, triple literals t, the triangle marginals, and a `pol` that bounds the eliminated part by the new matrix. Elimination is a lower-bound chain rather than an `obju` equality, extension variables are reused per (j, k) across nodes, and per-node inequalities are deleted on backtrack. The veripb-questions task records whether RUP derives the triangle marginals and the coefficient limits. RII is in `crates/campion-pbqp/src/reduction.rs` with created matrices in an arena; elimination events carry the produced edge and matrix (D19). A root RII that creates an edge also leaves the Δ-certificate out today (`exact.rs`, Certificates); proof mode must justify the root bound in that case as well. Read the [proofs slice](../slices/proofs.md). The family-free `rup`, `pol` and `red` writers come from clique-004 in `campion-proof` (`.zdev/clique/brief.md`, "Proofs"); use and extend that API rather than writing PBQP-specific ones.

## Boundaries

- RM stays refused; it is the next task.
- Proof mode keeps refusing every feature without a proof step.

## Done when

- [x] Proof mode accepts configurations with RII, and proofs log each RII elimination at the root and during search.
- [x] Tier-1 tests write proofs with RII on brute-forceable generated instances that trigger it, and a tier-2 check runs VeriPB with every proof accepted.
- [x] VeriPB accepts the proofs of `pbqp.dfs_bab_rii` and `pbqp.dfs_bab_wdeg_edac_rii` on every instance of the proof manifest that finishes within its limit, and the task result reports their overhead against the same configurations without RII.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

Proof mode accepts RII: each elimination at the root and during search is logged with red-introduced triple literals (y-form), cached triangle facts and per-node entry-death clauses, and VeriPB accepts every manifest proof of dfs-bab-rii and dfs-bab-wdeg-edac-rii that finishes within its limit. Finished CELAR6-SUB0 RII proofs (1.7-3.9 GB) do not check within 600 s; the timeout and manifest are unchanged.

Validation:

- just check passed; just veripb passed (8 pbqp, 5 proof tests); just proof-check 52 accepted, 0 rejected, 0 timeouts; node counts match the 37e4b87 baseline on all 50 finished runs; independent Codex verifier PASS with no findings.
