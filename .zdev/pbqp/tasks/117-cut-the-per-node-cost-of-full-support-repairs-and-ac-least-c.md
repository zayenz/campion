+++
schema_version = 1
id = "pbqp-117"
key = "per-node-round-5"
area = "pbqp"
status = "done"
complexity = "advanced"
afk = true
priority = "high"
slice = "perf"
blocked_by = []
+++
# Cut the per-node cost of full-support repairs and AC* least costs

## Outcome

A search node costs measurably fewer instructions on the pairwise track, with node counts and proofs unchanged.

## Context

pbqp-113 and pbqp-114 cut instructions per node on CELAR6-SUB1 by 29% and then 10.8%. pbqp-114's after-profile, in its subsection of [toulbar2-gap.md](../background/toulbar2-gap.md), keeps the DAC and EAC full supports as the largest phase at 32%. The scan in `find_full_support` is half of that. Most of the rest is the repair outside the scan: `least_extensions` builds a line for each pair of own and partner option through `matrix.cost`, and `give_oriented` allocates three vectors per repair, whose reusable scratch space would make `FullSupports` generic over the cost. AC*'s `least_cost` comes next at 26% for edge projection. The release-profile settings that pbqp-108 measured (fat LTO with codegen-units = 1 at -7.3%) remain a user decision. Follow the method of pbqp-113 and pbqp-114: a base build from a clean worktree, instructions retired per node from the difference between node limits N and 2N (median of three), one change at a time, kept only if it helps, an inline ablation where inline attributes are added, a node-limited identity sweep and a proof cmp. Read the [perf slice](../slices/perf.md).

## Boundaries

- No change to propagation strength, ordering or any result.
- No change to the workspace `[profile.release]` without a user decision.
- No unsafe code.

## Done when

- [x] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [x] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, a per-change table including dropped attempts and the reasons, and the after-profile's next target.
- [x] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.

## Result

FullSupports is generic over the cost and repairs through scratch buffers instead of three vectors per repair (-4.5% on CELAR6-SUB1), and find_full_support reads unary costs through a view built only after the residue check fails (-2.4%). Instructions per node fell 7.1% on CELAR6-SUB1 (1.102 M to 1.024 M), 5.1% on cap131, 8.7% on regalloc-30-1 and 5.6% for dfs_bab. An own-major least_extensions loop and forcing AC* least_cost inline missed the keep rule and were dropped. Next: an orientation-typed line for AC* least_cost and least_extensions.

Validation:

- just check exit 0 after the last code change. Series: 108 N/2N pairs, 0 mismatches. Identity sweep: 152 records over 17 sequential configurations plus portfolio and phbfs at one thread, 0 mismatches. Proof cmp: 172 files byte-identical. The verifier reran cargo test in release and debug, clippy with and without default features, fmt and a fresh 250-node subset: all pass. Load 506-700, so instructions are the primary figure.
