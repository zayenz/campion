+++
schema_version = 1
id = "pbqp-113"
key = "per-node-round-3"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "perf"
blocked_by = ["pbqp-108"]
+++
# Cut the per-node cost of reparametrised cost reads and support checks

## Outcome

A search node costs measurably fewer instructions on the pairwise track, with node counts and proofs unchanged.

## Context

pbqp-108 cut AC* and full-support work per node by 36% in instructions on CELAR6-SUB1 (2.684 M to 1.724 M). Its after-profile, in the pbqp-108 subsection of [toulbar2-gap.md](../background/toulbar2-gap.md), names the next targets. First, `ReparametrisedLine::cost` with the inlined `minus_sum` takes 18.6% of self time and subtracts Δ(own) once per entry where once per line would do. Second, `WorkingGraph::view` takes 5.6%, and `is_support` looks the matrix up again for every option instead of once per revision. Third, the NC buckets take 9.1%. pbqp-108 also measured release-profile settings in a scratch build: fat LTO with codegen-units = 1 gives a further -7.3% instructions per node, codegen-units = 1 alone -4.3% and thin LTO -1.5%. Changing the workspace `[profile.release]` stays a user decision. Follow pbqp-108's method: a base build from a clean worktree, instructions retired per node from the difference between node limits N and 2N (median of three), one change at a time, kept only if it helps, a node-limited identity sweep, and a proof cmp. Read the [perf slice](../slices/perf.md).

## Boundaries

- No change to propagation strength, ordering or any result.
- No change to the workspace `[profile.release]` without a user decision.

## Done when

- [x] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [x] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, a per-change table including dropped attempts and the reasons, and the after-profile's next target.
- [x] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.

## Result

Cut instructions per node by 29 percent on CELAR6-SUB1 (cap131 -22.7, regalloc-30-1 -21.2, plain dfs_bab -23.0) with search unchanged. Kept: inlined line read, Cost::minus_sum with an i64 checked fast path, endpoints read from the edge record only, one matrix view per edge revision and full-support loop, and an early return in the NC prune. Dropped with figures: NC single subtraction, its inline variant, and a scratch bitset for buckets. Evidence and the next targets are in the toulbar2-gap background section.

Validation:

- Identity sweep 120 records 0 mismatches (13 sequential configurations plus portfolio and phbfs at one thread); 146 proof files byte-identical; just check exit 0; clippy and fmt clean. Independent verifier PASS: matched the old cost arithmetic on about one million i64 and f64 cases each, re-ran HEAD against final on two instances, and reproduced the figures.
