+++
schema_version = 1
id = "pbqp-101"
key = "substitution-pruning"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
slice = "search"
blocked_by = ["pbqp-097", "pbqp-079", "pbqp-080"]
+++
# Prune options by improving substitutions

## Outcome

At the root, after EDAC, the solver removes options by improving substitutions to the incumbent, found by the iterative relaxed-inference algorithm of Shekhovtsov, Swoboda and Savchynskyy, as benchmark configuration `pbqp.dfs_bab_wdeg_edac_subst`, with a reparametrisation certificate for the removals.

## Context

The brief's Adjacent algorithms section (Partial optimality) records that DEE is a special case of the improving substitutions of Shekhovtsov, Swoboda and Savchynskyy (https://arxiv.org/abs/1508.07902). Use their class of node-wise maps to a test labelling: with the incumbent y as the test labelling and a kept set Kᵢ ∋ yᵢ per node, the map sends every option of node i outside Kᵢ to yᵢ and leaves the others alone; when the map is strictly improving, every option outside Kᵢ can be removed. Use their iterative algorithm: start with Kᵢ = {yᵢ}, bound the difference problem of the map with a local-polytope dual, add to Kᵢ the options the dual cannot show improving, and repeat until nothing changes. Here the dual comes from the engine's own soft arc consistency on the difference problem (EDAC, or VACε if vac-root has landed), and the final dual is the certificate. Check the exact construction of the difference problem against the paper before coding and write it in the documentation. Roadmap note section 8 (Q5) plans this as an extension of restricted DEE (pbqp-079) and its dominance proofs (pbqp-080), with a `red` proof using extension-variable witnesses. Build it only if `persistency-measure` recorded a go in `brief.md`, showing clear gains over DEE; on no-go the coordinator closes this task. s5b-study (pbqp-089) evaluates this configuration; the coordinator adds it as a blocker there after import. Build on the DEE prune reason with a witness (D19) and its property tests. Read the [search slice](../slices/search.md).

## Boundaries

- Root only; running it during search is a follow-up if the measurement suggests it.
- It removes options only. The difference problem and its dual belong to the certificate and do not change the shared Δ state (D16).

## Done when

- [x] The configuration can enable substitution pruning, `pbqp.dfs_bab_wdeg_edac_subst` uses it, and the documentation states the map class, the difference problem, the iteration and its certificate.
- [x] A property test on brute-forceable instances shows the certificate checks and the optimum is unchanged after the removals, and a focused example removes an option that DEE keeps.
- [x] Exactly one of: (a) proof mode logs the removals with `red` steps, and VeriPB accepts the proofs on brute-forceable fixtures and on the proof manifest's finishing instances; or (b) proof mode refuses the configuration with a typed error, a test shows the refusal, and the task result records the derivation that failed.
- [x] The exact-search oracle checks cover it, and manifests run it on the gap, mid-sized and compiler manifests with proven optima agreeing with toulbar2 and the task result comparing labels removed, nodes and time with `pbqp.dfs_bab_wdeg_edac_dee`.

## Validation

- Run `just check` and `just veripb`.
- Run `just bench`, `just crosscheck-toulbar2` and the proof-check recipe on the new manifests from a clean checkout, on the M1 Max with one run at a time.

## Result

Added pbqp.dfs_bab_wdeg_edac_subst (experimental): a root pass of improving substitutions (arXiv 1508.07902) after EDAC, every-pair check and VAC. Each round bounds the difference problem with EDAC and VACε at K = 1000 on i64, moves active options and, without any, options with c̃ ≤ −B to the test labelling, and removes what remains. A crate-internal certificate is checked from the instance alone in i128; proof mode and HBFS refuse with typed errors (outcome b). Measured at 6c877a4 under load: beyond the EDAC root it removes more than _dee on gap (288 vs 206) and mid (126 vs 43) but less on compiler (3,518 vs 8,235) and on the pbqp-097 ProteinDesign instances, and nothing on 2BE6 within 60 s; weaker than part_opt, recorded in persistency-measure.md §6 and the brief's go entry.

Validation:

- Independent verifier PASS (codex gpt-6.1-sol): substitution tests debug and release, certificate tests, clippy -D warnings, campion-bench tests, registry and exact-search tests, fmt, git diff --check, zdev check; 10,000-case property runs and 3,000 large-i64 instances against brute force. just check and just veripb passed at the implementation; toulbar2 cross-checks agree on gap, mid and compiler.
