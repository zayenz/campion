+++
schema_version = 1
id = "pbqp-138"
key = "proof-per-node-work"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "proofs"
blocked_by = []
+++
# Cut per-node proof work so dfs-bab checks within ten times its solve

## Outcome

VeriPB's time on the CELAR6-SUB0 dfs-bab proof is split between pol derivations and hinted RUP, with per-node metrics. Either a logging change cuts the per-node work toward the 10× target, or a measured statement records that none of the tried changes reaches it. Both are acceptable results.

## Context

pbqp-109 (see 'Measured proof-check scaling (pbqp-109)' in ../background/primal-and-proofs.md) removed the solution-check cost. dfs-bab on CELAR6-SUB0 still checks in 72.9 s against a 3.289 s logged solve (22.2×). It writes about 70 hinted RUPs and 19 pols per node, and the D/C pols are written per bound removal.

Order of work (decided 2026-12-12 after the external review):

1. Measure first: split VeriPB's time between polynomial derivations and hinted RUP by ablation, and record per search node the checker seconds, total proof bytes, pols and RUPs.
2. Reuse one derived inequality across several removals, but only while its supporting state, cutoff and scope remain valid; a reused fact must not outlive the decision or cutoff it rests on.
3. Then minimise hint lists.

Other candidates from earlier notes: one D/C pol per propagation fixpoint and a smaller C in each pol. Time ablations separately from validity runs: a validity run checks every proof of the manifest, a timing run measures one variant at a time. The 10× target is a stopping condition: if the tried changes do not reach it, record the measured no-go rather than adding more machinery.

## Boundaries

- Proofs stay in VeriPB format 3.0 and checkable by the pinned VeriPB 3.0.2.
- Search is unchanged, and solving is not slowed to improve the ratio.
- Keep to CELAR6-SUB0 and the existing manifest.

## Done when

- [x] The background file records VeriPB's time on the CELAR6-SUB0 dfs-bab proof split between pol and hinted RUP by ablation, with checker seconds, proof bytes, pols and RUPs per search node, and the measured effect of each change tried.
- [x] If a change helps, it is in the logger, all proofs of benchmarks/pbqp-proof.toml still check, and the section states check time against logged solve time before and after; otherwise the section states the measured no-go against the 10× target.

## Validation

- Run `just check`.
- Run `just veripb`.
- Run `just proof-check`.
- Run 3 interleaved rounds per variant and report the median and range; record the load before and after each run and mark readings above the core count as measured under load.

## Result

Each removal by the bound now writes one pol instead of two, and each pol adds its sparse terms as a balanced sum. On CELAR6-SUB0 VeriPB's check falls from 75.7 to 45.4 CPU s (12.9 to 7.8 times the logged solve, target ten) with the same search. The stopping rule ended the task before lazy removal clauses.

Validation:

- just check: exit 0 before the rebase; clippy for the workspace and tests of the five affected crates after it
- just proof-check benchmarks/pbqp-proof.toml 1800 on the rebased code: 156 accepted, 0 rejected; 13 of 13 with root-only RII
- just veripb: exit 0
- Independent verifier: logger sound, counts reproduced exactly, check 7.2 times the logged solve in its own round; its two prose corrections applied
