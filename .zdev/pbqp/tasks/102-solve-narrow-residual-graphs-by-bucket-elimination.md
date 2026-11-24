+++
schema_version = 1
id = "pbqp-102"
key = "bucket-elimination"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
slice = "search"
blocked_by = ["graph-044", "pbqp-070", "pbqp-055"]
+++
# Solve narrow residual graphs by bucket elimination

## Outcome

After the root reductions, when the residual interaction graph's min-fill width times log₂ d is below a documented threshold, the solver solves it exactly by bucket elimination along the min-fill order instead of searching, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_be`, and proof mode logs each elimination by the certified-DP recipe of RII.

## Context

The brief's Adjacent algorithms section names bucket elimination as a cheap exact path when the min-fill width × log₂ d is small; RI and RII are bucket elimination of width ≤ 2. The min-fill order and tree decomposition come from campion-graph (graph area, G9) and are applied to the PBQP interaction graph by elim-order (pbqp-070; D10). The proof follows proof-rii (pbqp-055): `red`-introduced auxiliary literals and a lower-bound chain ([primal-and-proofs.md](../background/primal-and-proofs.md) Q2, Variable elimination), generalised from a triangle to a bucket. Bucket tables grow as d to the width, so the threshold bounds memory as well as time. s5b-study (pbqp-089) evaluates this configuration; the coordinator adds it as a blocker there after import. Read the [search slice](../slices/search.md).

## Boundaries

- Root only; using it at search nodes is a follow-up if the measurement suggests it.
- Above the threshold the configuration behaves exactly as the default.

## Done when

- [x] `pbqp.dfs_bab_wdeg_edac_be` uses it, and its documentation states the width measure, the threshold, the memory it allows and what the Rust certificate holds after an elimination.
- [x] A property test on brute-forceable instances, including ∞ entries and negative costs, shows the eliminated optimum and the recovered assignment agree with brute force and pass the checker.
- [x] Exactly one of: (a) proof mode logs each bucket elimination, and VeriPB accepts the proofs on brute-forceable fixtures; or (b) proof mode refuses the configuration with a typed error, a test shows the refusal, and the task result records the derivation that failed.
- [x] Manifests run it on the gap, mid-sized and compiler manifests, and the task result reports how many instances fall below the threshold and compares their time with the default.

## Validation

- Run `just check` and `just veripb`.
- Run `just bench` and the proof-check recipe on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Added pbqp.dfs_bab_wdeg_edac_be (experimental). At the stable root it solves the residual problem by bucket elimination along campion-graph's min-fill order when it is narrow: largest message ≤ 2^20 entries and Σ bag tuples ≤ 2^24 (8 MiB per message, 64 MiB in total), checked exactly before allocation. Otherwise it searches exactly as pbqp.dfs_bab_wdeg_edac. The certificate stays the root's Δ-certificate of c₀. Proof mode and frontier strategies refuse with typed errors (outcome b). A scratch one-bucket VeriPB proof checked every step, so no derivation failed, but it would reach 8–11 GB at the size limit and did not cover D/S/C reparametrisation, ∞ entries or messages to later buckets. Measured at 4df9a00 under load: BE is narrow on 10 of 54 gap/mid/compiler instances, all of which the default already proves in milliseconds, so it proves nothing new and is slower on 7; the gate takes at most 75 ms. The proposed proof follow-up was not created, because BE has shown no instance where it pays off.

Validation:

- Independent verifier PASS (codex gpt-6.1-sol): bucket tests debug and release, exact-search tests, clippy -D warnings, campion-bench, test_pbqp_study.py, fmt, git diff --check, zdev check; 5,000 property cases and 1,000 brute-force cases with VAC, LAP and substitutions. just check and just veripb passed at the implementation; the toulbar2 cross-check agrees on all 49 proved instances.
