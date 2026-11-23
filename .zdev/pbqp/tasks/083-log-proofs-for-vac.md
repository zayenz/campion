+++
schema_version = 1
id = "pbqp-083"
key = "vac-proof"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "normal"
slice = "search"
blocked_by = ["pbqp-082"]
+++
# Log proofs for VACε

## Outcome

Proof mode accepts `pbqp.dfs_bab_wdeg_vac_root` and `pbqp.dfs_bab_wdeg_vac`, justifying each bound from VAC with a `pol` combination on the scaled Δ-certificate divided by K, and VeriPB accepts their proofs.

## Context

[primal-and-proofs.md](../background/primal-and-proofs.md) Q2 says a Δ-certificate on the scaled instance with a cutting-planes division by K justifies ⌈c₀/K⌉, and D19 says intermediate EPTs need no logging. The veripb-questions task recorded VeriPB's arithmetic limits, which bound K. Read the [search slice](../slices/search.md).

## Boundaries

- If VeriPB cannot check the division step for some K, proof mode keeps refusing those solves with the typed error, and the record says why.

## Done when

- [x] Proof mode accepts both VAC configurations, or refuses exactly the solves the record names.
- [x] Tier-1 tests write proofs with VAC on brute-forceable instances where VAC raises c₀, and a tier-2 check runs VeriPB with every proof accepted.
- [x] VeriPB accepts the proofs on the proof manifest's finishing instances, and the task result reports the overhead.

## Validation

- Run `just check`.
- Run the proof-check recipe on the proof manifest from a clean checkout, on the M1 Max with one run at a time.

## Result

Proof mode covers VACε at the root and to its depth limit: residuals are K-scaled, bound steps are D + K·S against the scaled cutoff, and a stable root writes one division step (axiom weakening by residual mod K, then division by K) for offset + ⌈c₀/K⌉. VAC with RII or RM stays refused (untracked triple residuals). VeriPB accepts all 26 VAC proofs on the proof manifest; example.wcsp root 15 → 24 and proofs 3.4 → 0.5/0.3 MB.

Validation:

- just check exit 0; just veripb exit 0; just proof-check 129 accepted, 0 rejected, 1 non-VAC timeout (dfs-bab-rii CELAR6-SUB0), measured under load; independent codex verifier PASS.
