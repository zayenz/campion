+++
schema_version = 1
id = "pbqp-031"
key = "rii-in-search"
area = "pbqp"
status = "done"
complexity = "standard"
afk = true
priority = "low"
slice = "exact"
blocked_by = ["pbqp-027"]
+++
# Measure RII during search

## Outcome

A separate solver id runs the exact solver with RII during search, and its effect on nodes and time is measured.

## Context

Open question 13 in `.zdev/pbqp/brief.md` asks whether on-the-fly RII pays for its matrix creation and trail cost. RII is an optional rule of the engine's elimination class (propagation-engine task), and its matrices live in the per-worker arena released on undo (D4). ADR 0009 compares solvers through one manifest per id, so add a bench id such as `pbqp.dfs_bab_rii` rather than a flag, with one manifest each mirroring the exact-harness manifests for the register-allocation-like and grid generators.

## Boundaries

- Keep RII off in `pbqp.dfs_bab`; changing the default is a later decision.
- Do not register the new id in `algorithms.toml`.

## Done when

- [x] The RII variant matches brute force on generated instances.
- [x] The task result reports nodes and time of `pbqp.dfs_bab` and the RII variant on the register-allocation-like and grid manifests, and answers open question 13 for these instances.

## Validation

- Run `just check`.
- Run the exact-solver manifests for both ids.

## Result

Added exact::Config::rii and Config::DFS_BAB_RII (run-record id pbqp.dfs_bab_rii, a benchmark id not registered in algorithms.toml), with RII enabled at every search node; pbqp.dfs_bab keeps RII off and its results are unchanged. Runner Exact::DFS_BAB_RII, a campion-bench arm and benchmarks/pbqp-dfs-bab-rii.toml, a full copy of pbqp-dfs-bab.toml so both ids run identical instances. The RII config joins the brute-force cross-checks (i64 and dyadic f64), the K4, orderings, step-budget and id tests. Certificate docs: an edge created during root propagation leaves an i64 result without a certificate; reductions below the root keep the root certificate. Results (Apple M1 Max, medians of 21 interleaved runs incl. RN seed; node counts deterministic and reproduced by the verifier) on the regalloc and grid instances, dfs_bab vs dfs_bab_rii nodes/ms: regalloc-10-1 239/0.572 vs 1/0.117; regalloc-10-2 17/0.209 vs 7/0.205; regalloc-10-3 150/0.502 vs 109/0.497; regalloc-10-4 146/0.702 vs 89/0.520; regalloc-12-1 121/0.557 vs 7/0.181; regalloc-12-2 317/1.298 vs 61/0.416; grid-4x3-1 11/0.189 vs 3/0.133; grid-4x3-2 35/0.355 vs 7/0.178; grid-4x4-1 9/0.183 vs 3/0.145. Totals 1,045 to 287 nodes and 4.567 to 2.394 ms; RII also pushes fewer trail entries. OQ13 for these instances: yes, on-the-fly RII pays for its matrix creation and trail cost (1.4x to 239x fewer nodes, 1-79 % less time); it is 7-8 % slower only on instances solved at the root. Caveat: at 10 s on regalloc-60-1 and grid-10x10-1 (unproven by both) an RII node costs 1.6-2.7x more and the incumbent was worse on one and better on the other, so a mid-sized manifest both ids can prove should settle the default before changing it. Figures measured on the uncommitted task tree over a13761d and rerun from a clean checkout of this commit (target/zdev-plans/pbqp-031-results.md).

Validation:

- just check (just rust: 1,585 Rust tests; just python cpp: 503 Python, ctest 6/6); just msrv; brute-force cross-checks at 3,000 proptest cases
- both exact manifests run for both ids; 19/19 optima and node counts reproduced by the verifier
- after the coordinator's doc and test-name fix: just rust, zdev check pbqp, git diff --check
- verifier gpt-6.1-sol: certificate-doc finding fixed by the coordinator; clean-checkout rerun after commit
