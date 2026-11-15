+++
schema_version = 1
id = "pbqp-117"
key = "per-node-round-5"
area = "pbqp"
status = "open"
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

- [ ] A node-limited sweep of every sequential named configuration and the 1-thread portfolio and phbfs on the `benchmarks/pbqp-gap.toml` instances finds no difference in status, cost, lower bound or nodes against the base, and proofs from finished solves of `benchmarks/pbqp-proof.toml` are byte-identical.
- [ ] `toulbar2-gap.md` records instructions, cycles and user CPU per node before and after on CELAR6-SUB1, cap131 and regalloc-30-1, with commit and load average, a per-change table including dropped attempts and the reasons, and the after-profile's next target.
- [ ] Proof logging still passes its tier 1 tests.

## Validation

- Run `just check`.
- Run the identity sweep and proof cmp against a base build.
